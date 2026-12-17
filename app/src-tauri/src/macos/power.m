// macOS sleep and wake for HubDeck: release the deck before USB goes down and take it again after
// the machine wakes (same idea as PowerRegisterSuspendResumeNotification on Windows).
#import <CoreFoundation/CoreFoundation.h>
#import <IOKit/IOMessage.h>
#import <IOKit/pwr_mgt/IOPMLib.h>
#include <pthread.h>

typedef void (*mh_power_cb)(void *ctx, int kind);

static mh_power_cb g_cb;
static void *g_ctx;
static io_connect_t g_root_port;
static IONotificationPortRef g_notifyPort;
static io_object_t g_notifier;

static void power_callback(void *refcon, io_service_t service, natural_t messageType, void *messageArgument) {
    (void)refcon;
    (void)service;
    switch (messageType) {
        case kIOMessageCanSystemSleep:
            // idle sleep: do not veto; release only when sleep is certain
            IOAllowPowerChange(g_root_port, (long)messageArgument);
            break;
        case kIOMessageSystemWillSleep:
            // hand keys and dial back before USB power drops (callback may block briefly)
            if (g_cb) g_cb(g_ctx, 0);
            IOAllowPowerChange(g_root_port, (long)messageArgument);
            break;
        case kIOMessageSystemHasPoweredOn:
            if (g_cb) g_cb(g_ctx, 1);
            break;
        default:
            break;
    }
}

static void *power_thread(void *arg) {
    (void)arg;
    CFRunLoopRef rl = CFRunLoopGetCurrent();
    CFRunLoopSourceRef src = IONotificationPortGetRunLoopSource(g_notifyPort);
    CFRunLoopAddSource(rl, src, kCFRunLoopDefaultMode);
    CFRunLoopRun();
    return NULL;
}

/// Register for system sleep and wake. `cb(ctx, 0)` on will-sleep, `cb(ctx, 1)` after wake.
/// Starts a dedicated CFRunLoop thread; lives for the process. Returns 0 on success, -1 on failure.
int mh_watch_power(void *ctx, mh_power_cb cb) {
    g_ctx = ctx;
    g_cb = cb;
    g_root_port = IORegisterForSystemPower(NULL, &g_notifyPort, power_callback, &g_notifier);
    if (!g_root_port) {
        return -1;
    }
    pthread_t thread;
    if (pthread_create(&thread, NULL, power_thread, NULL) != 0) {
        IODeregisterForSystemPower(&g_notifier);
        IONotificationPortDestroy(g_notifyPort);
        g_root_port = 0;
        return -1;
    }
    pthread_detach(thread);
    return 0;
}
