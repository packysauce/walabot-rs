// fake-libusb — a stand-in for libusb-1.0, used to test the shim without a
// device, a driver, or the real libusb. It defines the five symbols the shim
// wraps (plus call counters) so `dlsym(RTLD_NEXT, ...)` has something to find.

#include <stdint.h>
#include <stddef.h>
#include <string.h>

typedef struct libusb_device_handle libusb_device_handle;

int fake_bulk_calls;
int fake_control_calls;
int fake_claim_calls;
int fake_release_calls;
int fake_reset_calls;
int fake_bulk_last_endpoint;
int fake_bulk_last_len;

int libusb_bulk_transfer(libusb_device_handle *dev, unsigned char endpoint,
                         unsigned char *data, int length, int *transferred,
                         unsigned int timeout) {
    (void)dev;
    (void)timeout;
    fake_bulk_calls++;
    fake_bulk_last_endpoint = endpoint;
    fake_bulk_last_len = length;
    if ((endpoint & 0x80) && data) {
        memset(data, 0x5A, (size_t)length);
    }
    if (transferred) {
        *transferred = length;
    }
    return 0;
}

int libusb_control_transfer(libusb_device_handle *dev, uint8_t bmRequestType,
                            uint8_t bRequest, uint16_t wValue, uint16_t wIndex,
                            unsigned char *data, uint16_t wLength,
                            unsigned int timeout) {
    (void)dev;
    (void)bRequest;
    (void)wValue;
    (void)wIndex;
    (void)timeout;
    fake_control_calls++;
    if ((bmRequestType & 0x80) && data) {
        memset(data, 0x5A, (size_t)wLength);
    }
    return (int)wLength;
}

int libusb_claim_interface(libusb_device_handle *dev, int interface_number) {
    (void)dev;
    (void)interface_number;
    fake_claim_calls++;
    return 0;
}

int libusb_release_interface(libusb_device_handle *dev, int interface_number) {
    (void)dev;
    (void)interface_number;
    fake_release_calls++;
    return 0;
}

int libusb_reset_device(libusb_device_handle *dev) {
    (void)dev;
    fake_reset_calls++;
    return 0;
}
