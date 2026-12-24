// macOS: pictures written several output reports at a time. hidapi's hid_write calls
// IOHIDDeviceSetReport, which waits for each 320-byte report before the next; on the owner's deck a
// q98 key panel took 121-133 ms (2026-10-30, ~8 pictures a second). IOHIDDeviceSetReportWithCallback
// (IOKit's documented asynchronous form of the same call) keeps several in flight on a device
// object of our own; the reports still go out in order on the device's output pipe.
//
// macOS answers every report with a message of its own, ~8700 a second with a scene on keys and dial.
// Taken on a dispatch queue each of them woke a thread: two thirds of HubDeck's processor time (2026-12-24).
// So the sending thread takes them itself, on its run loop, many at a time: with the queue full it sleeps for
// as long as half of the queue takes to go out, then finds that many answers waiting.
// Used by pictures.rs, under the module's lock. Built without ARC (build.rs).
#import <Foundation/Foundation.h>
#import <IOKit/IOKitLib.h>
#import <IOKit/hid/IOHIDDevice.h>
#include <mach/mach_time.h>
#include <stdbool.h>

// one report on the wire: 85.4 ms for 603, 26.3 for 162 (`examples/pipeline_mac.rs`)
#define REPORT_S 0.000140
#define MODE CFSTR("mh-device.pictures")

typedef struct {
    IOHIDDeviceRef device;
    // the run loop that takes the answers: the thread's that wrote last
    CFRunLoopRef loop;
    // the writes in flight, and the first one of a picture that failed
    int in_flight;
    int error;
    int depth;
} mh_pictures;

// One write's own copy of its report: freed when the write ends, even after a timeout.
typedef struct {
    mh_pictures *owner;
    uint8_t bytes[];
} mh_write;

static void write_done(void *context, IOReturn result, void *sender, IOHIDReportType type, uint32_t report_id, uint8_t *report, CFIndex length) {
    (void)sender; (void)type; (void)report_id; (void)report; (void)length;
    mh_write *w = context;
    mh_pictures *p = w->owner;
    if (result != kIOReturnSuccess && p->error == 0) p->error = result;
    p->in_flight--;
    free(w);
}

static double now(void) {
    static mach_timebase_info_data_t base;
    if (base.denom == 0) mach_timebase_info(&base);
    return (double)mach_absolute_time() * base.numer / base.denom / 1e9;
}

// Takes answers until no more than `want` writes are in flight; false when that took past the deadline.
static bool wait_for(mh_pictures *p, int want, double deadline) {
    while (p->in_flight > want) {
        double left = deadline - now();
        if (left <= 0) return false;
        // asleep while they go out; what came is then taken in one go, without a wait
        double sleep = (p->in_flight - want) * REPORT_S;
        usleep((useconds_t)((sleep < left ? sleep : left) * 1e6));
        int before = p->in_flight;
        while (p->in_flight > 0 && CFRunLoopRunInMode(MODE, 0, true) == kCFRunLoopRunHandledSource) {
        }
        // nothing at all: the module is slow or gone; wait for the next answer instead of asking again and again
        if (p->in_flight == before) CFRunLoopRunInMode(MODE, left < 0.02 ? left : 0.02, true);
    }
    return true;
}

// The answers come to the run loop of the thread that writes; another one may write the next picture.
static void take_here(mh_pictures *p) {
    CFRunLoopRef here = CFRunLoopGetCurrent();
    if (p->loop == here) return;
    if (p->loop) {
        IOHIDDeviceUnscheduleFromRunLoop(p->device, p->loop, MODE);
        CFRelease(p->loop);
    }
    p->loop = (CFRunLoopRef)CFRetain(here);
    IOHIDDeviceScheduleWithRunLoop(p->device, here, MODE);
}

static int write_reports(void *handle, const uint8_t *data, size_t len, size_t count, double timeout_s);

// Opens the HID service with this registry entry id (hidapi's `DevSrvsID:<id>` path) for writes,
// shared; NULL with *code set to IOKit's answer when it cannot be opened.
void *mh_pictures_open(uint64_t registry_id, int depth, int *code) {
    io_service_t service = IOServiceGetMatchingService(kIOMainPortDefault, IORegistryEntryIDMatching(registry_id));
    if (service == IO_OBJECT_NULL) {
        *code = kIOReturnNotFound;
        return NULL;
    }
    IOHIDDeviceRef device = IOHIDDeviceCreate(kCFAllocatorDefault, service);
    IOObjectRelease(service);
    if (device == NULL) {
        *code = kIOReturnNoDevice;
        return NULL;
    }
    IOReturn opened = IOHIDDeviceOpen(device, kIOHIDOptionsTypeNone);
    if (opened != kIOReturnSuccess) {
        CFRelease(device);
        *code = opened;
        return NULL;
    }
    mh_pictures *p = calloc(1, sizeof *p);
    p->device = device;
    p->depth = depth < 1 ? 1 : depth;
    *code = kIOReturnSuccess;
    return p;
}

// Writes `count` reports of `len` bytes each (back to back in `data`, the report id in each first
// byte), up to the depth at a time, and returns when every one has ended: 0, or the first failure
// as IOKit's code; kIOReturnTimeout when they did not end in `timeout_s`.
int mh_pictures_write(void *handle, const uint8_t *data, size_t len, size_t count, double timeout_s) {
    // the caller is a Rust thread with no pool of its own: what IOKit autoreleases for each call
    // would pile up (11 MB a minute at 19 pictures a second, 2026-10-30)
    @autoreleasepool {
        return write_reports(handle, data, len, count, timeout_s);
    }
}

static int write_reports(void *handle, const uint8_t *data, size_t len, size_t count, double timeout_s) {
    mh_pictures *p = handle;
    take_here(p);
    p->error = 0;
    double deadline = now() + timeout_s;
    int result = 0;
    for (size_t i = 0; i < count; i++) {
        if (p->in_flight >= p->depth && !wait_for(p, p->depth / 2, deadline)) {
            result = kIOReturnTimeout;
            break;
        }
        if (p->error != 0) break;
        mh_write *w = malloc(sizeof *w + len);
        w->owner = p;
        memcpy(w->bytes, data + i * len, len);
        p->in_flight++;
        IOReturn sent = IOHIDDeviceSetReportWithCallback(p->device, kIOHIDReportTypeOutput, w->bytes[0], w->bytes, (CFIndex)len, timeout_s, write_done, w);
        if (sent != kIOReturnSuccess) {
            free(w);
            p->in_flight--;
            result = sent;
            break;
        }
    }
    // every write ends before the next picture
    if (!wait_for(p, 0, deadline) && result == 0) {
        result = kIOReturnTimeout;
    }
    return result != 0 ? result : p->error;
}

void mh_pictures_close(void *handle) {
    @autoreleasepool {
        mh_pictures *p = handle;
        if (p->loop) take_here(p);
        bool ended = wait_for(p, 0, now() + 2);
        if (p->loop) {
            IOHIDDeviceUnscheduleFromRunLoop(p->device, p->loop, MODE);
            CFRelease(p->loop);
        }
        IOHIDDeviceClose(p->device, kIOHIDOptionsTypeNone);
        CFRelease(p->device);
        // a write that never came back still names this: a few bytes left rather than a crash
        if (ended) free(p);
    }
}
