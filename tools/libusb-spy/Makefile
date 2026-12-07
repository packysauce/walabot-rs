# libusb-spy — build the interposer and run its self-test.
#
#   make            build libusb-spy.so
#   make test       build + run the dlopen self-test (exits non-zero on failure)
#   make clean
#
# The self-test runs the shim the way production does: via LD_PRELOAD. That is
# what makes `dlsym(RTLD_NEXT, ...)` resolve — the shim must come *before* the
# real libusb in the load order. The test also dlopen()s the shim itself to
# resolve the weak Walabot_* entry points and to prove the shim loads as a
# library too.

CC      ?= cc
CFLAGS  ?= -Wall -Wextra -O2

SHIM    := libusb-spy.so
FAKE    := test/libfake-libusb.so
TEST    := test/test-spy
LOG     := test/spy-test.jsonl

.PHONY: all test clean

all: $(SHIM)

$(SHIM): libusb-spy.c
	$(CC) -shared -fPIC $(CFLAGS) -ldl -o $@ $<

$(FAKE): test/fake-libusb.c
	$(CC) -shared -fPIC $(CFLAGS) -Wl,-soname,libfake-libusb.so -o $@ $<

$(TEST): test/test-spy.c $(FAKE)
	$(CC) $(CFLAGS) -o $@ test/test-spy.c -L$(abspath test) -lfake-libusb -ldl \
		-Wl,-rpath,$(abspath test)

test: $(SHIM) $(TEST)
	LD_PRELOAD=$(abspath $(SHIM)) ./$(TEST)

clean:
	rm -f $(SHIM) $(FAKE) $(TEST) $(LOG)
