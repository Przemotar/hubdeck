// Spotify and Music asked by Apple events from this process. `osascript` did it before: a program
// started every second, each time looked over by the system's permission service (tccd, syspolicyd),
// beside a `pgrep` for each player (2026-12-24). The same Automation permission as before: macOS
// counted osascript's questions as HubDeck's. An event goes to the process that runs, so a question
// never starts a player. AESendMessage may be called on any thread.
#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#include <stdbool.h>

// a player that does not answer (it starts, it shows a dialog) must not hold the caller long
static const NSTimeInterval ANSWER_S = 2.0;

static NSAppleEventDescriptor *player(const char *bundle) {
    NSArray<NSRunningApplication *> *apps = [NSRunningApplication runningApplicationsWithBundleIdentifier:@(bundle)];
    pid_t pid = apps.firstObject ? apps.firstObject.processIdentifier : -1;
    return pid > 0 ? [NSAppleEventDescriptor descriptorWithProcessIdentifier:pid] : nil;
}

// `property <code> of <from>`; from nil: of the program itself
static NSAppleEventDescriptor *property(OSType code, NSAppleEventDescriptor *from) {
    NSAppleEventDescriptor *r = [NSAppleEventDescriptor recordDescriptor];
    [r setDescriptor:[NSAppleEventDescriptor descriptorWithTypeCode:typeProperty] forKeyword:keyAEDesiredClass];
    [r setDescriptor:[NSAppleEventDescriptor descriptorWithEnumCode:formPropertyID] forKeyword:keyAEKeyForm];
    [r setDescriptor:[NSAppleEventDescriptor descriptorWithTypeCode:code] forKeyword:keyAEKeyData];
    [r setDescriptor:from ?: [NSAppleEventDescriptor nullDescriptor] forKeyword:keyAEContainer];
    return [r coerceToDescriptorType:typeObjectSpecifier];
}

static NSAppleEventDescriptor *event(NSAppleEventDescriptor *to, OSType class, OSType id) {
    return [NSAppleEventDescriptor appleEventWithEventClass:class eventID:id targetDescriptor:to returnID:kAutoGenerateReturnID transactionID:kAnyTransactionID];
}

// The answer's value (nil for none); *ok says whether the player took the event.
static NSAppleEventDescriptor *ask(NSAppleEventDescriptor *e, BOOL *ok) {
    NSError *error = nil;
    NSAppleEventDescriptor *reply = [e sendEventWithOptions:NSAppleEventSendWaitForReply | NSAppleEventSendNeverInteract timeout:ANSWER_S error:&error];
    NSAppleEventDescriptor *code = [reply paramDescriptorForKeyword:keyErrorNumber];
    *ok = reply != nil && error == nil && (code == nil || code.int32Value == noErr);
    return *ok ? [reply paramDescriptorForKeyword:keyDirectObject] : nil;
}

static NSAppleEventDescriptor *get(NSAppleEventDescriptor *to, NSAppleEventDescriptor *what) {
    NSAppleEventDescriptor *e = event(to, kAECoreSuite, kAEGetData);
    [e setParamDescriptor:what forKeyword:keyDirectObject];
    BOOL ok;
    return ask(e, &ok);
}

// 1 plays (winding counts), 0 paused, -1 stopped, no song or no answer
static int state(NSAppleEventDescriptor *to) {
    switch (get(to, property('pPlS', nil)).enumCodeValue) {
        case 'kPSP': case 'kPSF': case 'kPSR': return 1;
        case 'kPSp': return 0;
        default: return -1;
    }
}

int mh_player_running(const char *bundle) {
    @autoreleasepool {
        return player(bundle) != nil;
    }
}

int mh_player_state(const char *bundle) {
    @autoreleasepool {
        NSAppleEventDescriptor *to = player(bundle);
        return to ? state(to) : -1;
    }
}

// The song as `state\ntitle\nartist\nartwork address\nposition\nlength` (seconds as the player gives
// them), malloc'd (mh_free); NULL when none plays or is paused. `art`: Spotify's `artwork url`.
char *mh_player_song(const char *bundle, int art) {
    @autoreleasepool {
        NSAppleEventDescriptor *to = player(bundle);
        int now = to ? state(to) : -1;
        if (now < 0) return NULL;
        NSAppleEventDescriptor *track = property('pTrk', nil);
        NSString *(^line)(OSType) = ^(OSType code) {
            NSString *s = get(to, property(code, track)).stringValue ?: @"";
            return [[s componentsSeparatedByCharactersInSet:NSCharacterSet.newlineCharacterSet] componentsJoinedByString:@" "];
        };
        NSString *title = line('pnam'), *artist = line('pArt'), *url = art ? line('aUrl') : @"";
        double at = get(to, property('pPos', nil)).doubleValue, of = get(to, property('pDur', track)).doubleValue;
        // the song changed between two questions: the next look tells it whole
        if (![line('pnam') isEqualToString:title]) return NULL;
        return strdup([NSString stringWithFormat:@"%d\n%@\n%@\n%@\n%f\n%f", now, title, artist, url, at, of].UTF8String);
    }
}

// A command without parameters (`playpause`, `next track`): its event's class and id. 1 when it was taken.
int mh_player_command(const char *bundle, uint32_t class, uint32_t id) {
    @autoreleasepool {
        NSAppleEventDescriptor *to = player(bundle);
        BOOL ok = NO;
        if (to) ask(event(to, class, id), &ok);
        return ok;
    }
}

// Go to `seconds` in the song, or by so many from where it is. 1 when it was taken.
int mh_player_seek(const char *bundle, double seconds, int by) {
    @autoreleasepool {
        NSAppleEventDescriptor *to = player(bundle), *where = property('pPos', nil);
        if (!to) return 0;
        if (by) seconds += get(to, where).doubleValue;
        NSAppleEventDescriptor *e = event(to, kAECoreSuite, kAESetData);
        [e setParamDescriptor:where forKeyword:keyDirectObject];
        [e setParamDescriptor:[NSAppleEventDescriptor descriptorWithDouble:seconds < 0 ? 0 : seconds] forKeyword:keyAEData];
        BOOL ok = NO;
        ask(e, &ok);
        return ok;
    }
}

// The processes with a window on the screen now (of this Space), at most `max` of them, the front one first; how many.
// NSRunningApplication's isHidden stays as it was first read in a process whose main loop does not serve it (2026-12-24),
// this is asked anew each time. Numbers and places only: no permission is needed for them.
int mh_on_screen(int32_t *pids, int max) {
    int n = 0;
    @autoreleasepool {
        NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
        for (NSDictionary *w in windows) {
            if ([w[(id)kCGWindowLayer] intValue] != 0 || [w[(id)kCGWindowAlpha] doubleValue] <= 0) continue;
            int32_t pid = [w[(id)kCGWindowOwnerPID] intValue];
            bool known = false;
            for (int i = 0; i < n; i++) known |= pids[i] == pid;
            if (!known && n < max) pids[n++] = pid;
        }
    }
    return n;
}
