// libusb-spy — an LD_PRELOAD interposer that records every libusb transfer the
// Walabot SDK makes, labelled with the API call that caused it.
//
// Contract:
//   * never changes a return value or an argument — every wrapper forwards to the
//     real symbol and returns whatever it returned;
//   * never crashes the host — logging failures are silent, non-fatal;
//   * one JSON object per transfer, flushed per line, appended to `walabot-spy.jsonl`
//     (override with WALABOT_SPY_LOG).
//
// The Walabot_* entry points are `weak`: the shim must load even when the SDK
// is absent, and it still logs (with `api:null`). When the SDK is present the
// preloaded weak symbol interposes (preloaded objects win the symbol search),
// so the wrapper sets the label then forwards via dlsym(RTLD_NEXT, ...).

#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

/* libusb types, forward-declared so the shim has no libusb.h dependency. */
typedef struct libusb_device_handle libusb_device_handle;

/* The Walabot API call currently in progress, or NULL when a transfer is not
 * attributable to one. Set by the weak Walabot_* wrappers. */
static const char *g_api;

static void set_api(const char *name) { g_api = name; }
static const char *current_api(void) { return g_api; }

/* ------------------------------------------------------------------ logging */

static uint64_t mono_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) {
        return 0;
    }
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

static FILE *spy_log(void) {
    static FILE *f;
    static int init;
    if (init) {
        return f;
    }
    init = 1;
    const char *path = getenv("WALABOT_SPY_LOG");
    if (!path || !*path) {
        path = "walabot-spy.jsonl";
    }
    f = fopen(path, "a");
    return f;
}

/* Append one interposer-log line. `data`/`hex_n` may be 0/NULL. */
static void log_event(const char *api, const char *dir, unsigned ep,
                      int len, int ret, int status,
                      const unsigned char *data, size_t hex_n) {
    FILE *f = spy_log();
    if (!f) {
        return;
    }

    char hex[65];
    static const char lut[] = "0123456789abcdef";
    size_t n = hex_n > 32 ? 32 : hex_n;
    size_t i;
    for (i = 0; i < n; i++) {
        unsigned char c = data[i];
        hex[2 * i] = lut[c >> 4];
        hex[2 * i + 1] = lut[c & 0x0f];
    }
    hex[2 * n] = '\0';

    char api_json[160];
    if (api) {
        size_t a = 0;
        api_json[a++] = '"';
        for (const char *p = api; *p && a + 2 < sizeof(api_json); p++) {
            char c = *p;
            if (c == '"' || c == '\\') {
                api_json[a++] = '\\';
            }
            api_json[a++] = c;
        }
        api_json[a++] = '"';
        api_json[a] = '\0';
    } else {
        snprintf(api_json, sizeof(api_json), "null");
    }

    char line[512];
    int cx = snprintf(line, sizeof(line),
                      "{\"t\":%llu,\"api\":%s,\"dir\":\"%s\",\"ep\":%u,"
                      "\"len\":%d,\"ret\":%d,\"status\":%d,\"hex\":\"%s\"}\n",
                      (unsigned long long)mono_ns(), api_json, dir, ep,
                      len, ret, status, hex);
    if (cx < 0 || (size_t)cx >= sizeof(line)) {
        return;
    }
    fwrite(line, 1, (size_t)cx, f);
    fflush(f);
}

/* ------------------------------------------------------------ libusb shims */

typedef int (*bulk_fn)(libusb_device_handle *, unsigned char, unsigned char *,
                       int, int *, unsigned int);
typedef int (*control_fn)(libusb_device_handle *, uint8_t, uint8_t, uint16_t,
                          uint16_t, unsigned char *, uint16_t, unsigned int);
typedef int (*iface_fn)(libusb_device_handle *, int);
typedef int (*reset_fn)(libusb_device_handle *);

int libusb_bulk_transfer(libusb_device_handle *dev, unsigned char endpoint,
                         unsigned char *data, int length, int *transferred,
                         unsigned int timeout) {
    static bulk_fn real;
    if (!real) {
        real = (bulk_fn)dlsym(RTLD_NEXT, "libusb_bulk_transfer");
    }
    if (!real) {
        return -12; /* LIBUSB_ERROR_NOT_SUPPORTED */
    }
    int ret = real(dev, endpoint, data, length, transferred, timeout);

    const char *dir = (endpoint & 0x80) ? "in" : "out";
    int status = 0;
    if (ret == 0 && transferred) {
        status = *transferred;
    }
    log_event(current_api(), dir, endpoint, length, ret, status,
              data, status > 0 ? (size_t)status : 0);
    return ret;
}

int libusb_control_transfer(libusb_device_handle *dev, uint8_t bmRequestType,
                            uint8_t bRequest, uint16_t wValue, uint16_t wIndex,
                            unsigned char *data, uint16_t wLength,
                            unsigned int timeout) {
    static control_fn real;
    if (!real) {
        real = (control_fn)dlsym(RTLD_NEXT, "libusb_control_transfer");
    }
    if (!real) {
        return -12; /* LIBUSB_ERROR_NOT_SUPPORTED */
    }
    int ret = real(dev, bmRequestType, bRequest, wValue, wIndex,
                   data, wLength, timeout);

    const char *dir = (bmRequestType & 0x80) ? "in" : "out";
    int status = ret >= 0 ? ret : 0;
    log_event(current_api(), dir, 0 /* control endpoint */, wLength, ret, status,
              data, status > 0 ? (size_t)status : 0);
    return ret;
}

int libusb_claim_interface(libusb_device_handle *dev, int interface_number) {
    static iface_fn real;
    if (!real) {
        real = (iface_fn)dlsym(RTLD_NEXT, "libusb_claim_interface");
    }
    if (!real) {
        return -12;
    }
    return real(dev, interface_number);
}

int libusb_release_interface(libusb_device_handle *dev, int interface_number) {
    static iface_fn real;
    if (!real) {
        real = (iface_fn)dlsym(RTLD_NEXT, "libusb_release_interface");
    }
    if (!real) {
        return -12;
    }
    return real(dev, interface_number);
}

int libusb_reset_device(libusb_device_handle *dev) {
    static reset_fn real;
    if (!real) {
        real = (reset_fn)dlsym(RTLD_NEXT, "libusb_reset_device");
    }
    if (!real) {
        return -12;
    }
    return real(dev);
}

/* ------------------------------------------------------ Walabot API shims */

typedef int (*walabot0_fn)(void);
typedef int (*walabot1i_fn)(int);
typedef int (*walabot3d_fn)(double, double, double);
typedef int (*get_raw_slice_fn)(int **, int *, int *, double *, double *);
typedef int (*get_signal_fn)(int, int, double **, double **, int *);
typedef int (*get_antenna_fn)(int, double *, double *, double *);

#define WALABOT0(name)                                                        \
    __attribute__((weak)) int name(void) {                                    \
        set_api(#name);                                                       \
        walabot0_fn f = (walabot0_fn)dlsym(RTLD_NEXT, #name);                 \
        return f ? f() : 0;                                                   \
    }

#define WALABOT1I(name)                                                       \
    __attribute__((weak)) int name(int a) {                                   \
        set_api(#name);                                                       \
        walabot1i_fn f = (walabot1i_fn)dlsym(RTLD_NEXT, #name);               \
        return f ? f(a) : 0;                                                  \
    }

#define WALABOT3D(name)                                                       \
    __attribute__((weak)) int name(double a, double b, double c) {            \
        set_api(#name);                                                       \
        walabot3d_fn f = (walabot3d_fn)dlsym(RTLD_NEXT, #name);               \
        return f ? f(a, b, c) : 0;                                            \
    }

WALABOT0(Walabot_ConnectAny)
WALABOT0(Walabot_Disconnect)
WALABOT0(Walabot_Start)
WALABOT0(Walabot_Trigger)
WALABOT0(Walabot_StartCalibration)
WALABOT1I(Walabot_SetProfile)
WALABOT1I(Walabot_SetDynamicImageFilter)
WALABOT3D(Walabot_SetArenaX)
WALABOT3D(Walabot_SetArenaY)
WALABOT3D(Walabot_SetArenaZ)
WALABOT3D(Walabot_SetArenaR)
WALABOT3D(Walabot_SetArenaTheta)
WALABOT3D(Walabot_SetArenaPhi)

__attribute__((weak)) int Walabot_GetRawImageSlice(int **rasterImage,
                                                   int *sizeX, int *sizeY,
                                                   double *sliceDepth,
                                                   double *power) {
    set_api("Walabot_GetRawImageSlice");
    get_raw_slice_fn f =
        (get_raw_slice_fn)dlsym(RTLD_NEXT, "Walabot_GetRawImageSlice");
    return f ? f(rasterImage, sizeX, sizeY, sliceDepth, power) : 0;
}

__attribute__((weak)) int Walabot_GetSignal(int txAntenna, int rxAntenna,
                                            double **signal, double **timeAxis,
                                            int *numSamples) {
    set_api("Walabot_GetSignal");
    get_signal_fn f = (get_signal_fn)dlsym(RTLD_NEXT, "Walabot_GetSignal");
    return f ? f(txAntenna, rxAntenna, signal, timeAxis, numSamples) : 0;
}

__attribute__((weak)) int Walabot_GetAntennaLocation(int antennaNum, double *X,
                                                     double *Y, double *Z) {
    set_api("Walabot_GetAntennaLocation");
    get_antenna_fn f =
        (get_antenna_fn)dlsym(RTLD_NEXT, "Walabot_GetAntennaLocation");
    return f ? f(antennaNum, X, Y, Z) : 0;
}
