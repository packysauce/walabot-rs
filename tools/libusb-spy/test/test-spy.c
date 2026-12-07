// test-spy — exercise the shim without a device.
//
// The shim is loaded two ways:
//   * by LD_PRELOAD (set by `make test`), which is what makes the strong
//     `libusb_*` wrappers interpose and lets `dlsym(RTLD_NEXT, ...)` reach the
//     real library (here, fake-libusb, linked as a dependency);
//   * by dlopen(), to resolve the weak `Walabot_*` entry points and to prove
//     the shim loads as an ordinary shared object too.
//
// It asserts (a) every call still reached the real symbol (fake-libusb counters
// advance) and (b) one valid JSONL line per transfer call appears in the log.

#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct libusb_device_handle libusb_device_handle;

/* The symbols the shim wraps, as implemented by fake-libusb (DT_NEEDED). At
 * runtime the preloaded shim interposes these calls. */
extern int libusb_bulk_transfer(libusb_device_handle *, unsigned char,
                                unsigned char *, int, int *, unsigned int);
extern int libusb_control_transfer(libusb_device_handle *, uint8_t, uint8_t,
                                   uint16_t, uint16_t, unsigned char *, uint16_t,
                                   unsigned int);
extern int libusb_claim_interface(libusb_device_handle *, int);
extern int libusb_release_interface(libusb_device_handle *, int);
extern int libusb_reset_device(libusb_device_handle *);
typedef int (*walabot0_fn)(void);

/* fake-libusb counters, exported for the assertion "the call still happened". */
extern int fake_bulk_calls;
extern int fake_control_calls;
extern int fake_claim_calls;
extern int fake_release_calls;
extern int fake_reset_calls;
extern int fake_bulk_last_endpoint;

static int failures;

static void check(int ok, const char *msg) {
    if (ok) {
        printf("ok   %s\n", msg);
    } else {
        printf("FAIL %s\n", msg);
        failures++;
    }
}

static int line_has(const char *line, const char *sub) {
    return line && strstr(line, sub) != NULL;
}

static void check_line(const char *line, const char *sub, const char *msg) {
    check(line_has(line, sub), msg);
}

static int is_json_object(const char *line) {
    size_t n = line ? strlen(line) : 0;
    while (n && (line[n - 1] == '\n' || line[n - 1] == '\r')) {
        n--;
    }
    return n >= 2 && line[0] == '{' && line[n - 1] == '}';
}

int main(void) {
    const char *log_path = "./test/spy-test.jsonl";

    remove(log_path);
    setenv("WALABOT_SPY_LOG", log_path, 1);

    /* Load the shim as a library too (it is also already LD_PRELOADed). */
    void *shim = dlopen("./libusb-spy.so", RTLD_NOW | RTLD_GLOBAL);
    if (!shim) {
        fprintf(stderr, "dlopen shim: %s\n", dlerror());
        return 2;
    }
    dlerror(); /* clear */

    walabot0_fn trigger = (walabot0_fn)dlsym(shim, "Walabot_Trigger");
    check(trigger != NULL, "weak Walabot_Trigger resolves through the shim");

    libusb_device_handle *dev = NULL;

    /* 1. bulk OUT, before any API call: should land with api:null. */
    unsigned char outbuf[64];
    memset(outbuf, 0x11, sizeof(outbuf));
    int xfer = -1;
    int r = libusb_bulk_transfer(dev, 0x01, outbuf, (int)sizeof(outbuf), &xfer,
                                 0);
    check(r == 0 && xfer == 64, "bulk OUT returned 0 and moved 64 bytes");
    check(fake_bulk_calls == 1, "bulk OUT reached fake-libusb");

    /* 2. an API call: the next transfer must be attributed to it. */
    check(trigger() == 0, "Walabot_Trigger runs through the weak shim");

    /* 3. bulk IN. */
    unsigned char inbuf[4096];
    memset(inbuf, 0, sizeof(inbuf));
    xfer = -1;
    r = libusb_bulk_transfer(dev, 0x81, inbuf, (int)sizeof(inbuf), &xfer, 0);
    check(r == 0 && xfer == 4096, "bulk IN returned 0 and moved 4096 bytes");
    check(fake_bulk_calls == 2, "bulk IN reached fake-libusb");
    check(fake_bulk_last_endpoint == 0x81, "endpoint passed through unchanged");
    check(inbuf[0] == 0x5A, "fake filled the IN buffer (call actually happened)");

    /* 4. control IN. */
    unsigned char ctrl[8];
    memset(ctrl, 0, sizeof(ctrl));
    r = libusb_control_transfer(dev, 0x80, 0x00, 0, 0, ctrl,
                               (uint16_t)sizeof(ctrl), 0);
    check(r == 8, "control IN returned its transfer length");
    check(fake_control_calls == 1, "control IN reached fake-libusb");

    /* 5. claim/release/reset: forwarded transparently, no log line. */
    check(libusb_claim_interface(dev, 0) == 0 && fake_claim_calls == 1,
          "claim forwarded");
    check(libusb_release_interface(dev, 0) == 0 && fake_release_calls == 1,
          "release forwarded");
    check(libusb_reset_device(dev) == 0 && fake_reset_calls == 1,
          "reset forwarded");

    /* Read the log and assert three lines (one per transfer), valid shape. */
    FILE *f = fopen(log_path, "r");
    check(f != NULL, "log file exists");
    if (!f) {
        return 1;
    }

    char lines[4][512];
    int n = 0;
    while (n < 4 && fgets(lines[n], sizeof(lines[n]), f)) {
        n++;
    }
    fclose(f);

    check(n == 3, "exactly one JSONL line per transfer call (3)");
    if (n == 3) {
        check(is_json_object(lines[0]), "line 1 is a full JSON object");
        check(is_json_object(lines[1]), "line 2 is a full JSON object");
        check(is_json_object(lines[2]), "line 3 is a full JSON object");

        check_line(lines[0], "\"t\":", "line 1 has a timestamp");
        check_line(lines[0], "\"api\":null", "line 1 api is null");
        check_line(lines[0], "\"dir\":\"out\"", "line 1 dir out");
        check_line(lines[0], "\"ep\":1", "line 1 ep 1");

        check_line(lines[1], "\"api\":\"Walabot_Trigger\"",
                   "bulk IN attributed to Walabot_Trigger");
        check_line(lines[1], "\"dir\":\"in\"", "bulk IN dir in");
        check_line(lines[1], "\"ep\":129", "bulk IN ep 129");
        check_line(lines[1], "\"hex\":\"5a5a",
                   "bulk IN hex carries the fake payload");

        check_line(lines[2], "\"api\":\"Walabot_Trigger\"",
                   "control attributed to Walabot_Trigger");
        check_line(lines[2], "\"ep\":0", "control ep is 0");
        check_line(lines[2], "\"dir\":\"in\"", "control dir in");
    }

    printf("---\n");
    if (failures) {
        printf("FAILED: %d assertion(s)\n", failures);
        return 1;
    }
    printf("PASS\n");
    return 0;
}
