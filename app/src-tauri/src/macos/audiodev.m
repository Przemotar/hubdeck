// The sound devices of a Mac and which is the default one, straight from Core Audio (engine/audiodev.rs).
#import <CoreAudio/CoreAudio.h>
#import <Foundation/Foundation.h>

static AudioObjectPropertyAddress at(AudioObjectPropertySelector what, AudioObjectPropertyScope scope) {
    return (AudioObjectPropertyAddress){what, scope, kAudioObjectPropertyElementMain};
}

static AudioObjectPropertySelector chosen(int input) {
    return input ? kAudioHardwarePropertyDefaultInputDevice : kAudioHardwarePropertyDefaultOutputDevice;
}

static NSString *text(AudioObjectID device, AudioObjectPropertySelector what) {
    AudioObjectPropertyAddress a = at(what, kAudioObjectPropertyScopeGlobal);
    CFStringRef s = NULL;
    UInt32 size = sizeof s;
    if (AudioObjectGetPropertyData(device, &a, 0, NULL, &size, &s) != noErr || !s) return @"";
    return (__bridge_transfer NSString *)s;
}

static UInt32 number(AudioObjectID device, AudioObjectPropertySelector what, AudioObjectPropertyScope scope) {
    AudioObjectPropertyAddress a = at(what, scope);
    UInt32 v = 0, size = sizeof v;
    return AudioObjectGetPropertyData(device, &a, 0, NULL, &size, &v) == noErr ? v : 0;
}

static NSArray<NSNumber *> *devices(int input) {
    AudioObjectPropertyAddress a = at(kAudioHardwarePropertyDevices, kAudioObjectPropertyScopeGlobal);
    UInt32 size = 0;
    if (AudioObjectGetPropertyDataSize(kAudioObjectSystemObject, &a, 0, NULL, &size) != noErr) return nil;
    NSMutableData *ids = [NSMutableData dataWithLength:size];
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &a, 0, NULL, &size, ids.mutableBytes) != noErr) return nil;
    NSMutableArray *out = [NSMutableArray array];
    AudioObjectPropertyScope scope = input ? kAudioObjectPropertyScopeInput : kAudioObjectPropertyScopeOutput;
    for (UInt32 i = 0; i < size / sizeof(AudioObjectID); i++) {
        AudioObjectID d = ((const AudioObjectID *)ids.bytes)[i];
        AudioObjectPropertyAddress streams = at(kAudioDevicePropertyStreams, scope);
        UInt32 room = 0;
        // one that plays (or hears) nothing, and one its maker hides
        if (AudioObjectGetPropertyDataSize(d, &streams, 0, NULL, &room) != noErr || room == 0 || number(d, kAudioDevicePropertyIsHidden, kAudioObjectPropertyScopeGlobal)) continue;
        // what HubDeck itself makes to hear the music and to set one program's volume
        if ([text(d, kAudioObjectPropertyName) hasPrefix:@"HubDeck "]) continue;
        [out addObject:@(d)];
    }
    return out;
}

// `<uid>\t<name>\t<1 for the default one>` a line, malloc'd (mh_free); NULL when Core Audio does not answer.
char *mh_audio_devices(int input) {
    @autoreleasepool {
        NSArray<NSNumber *> *all = devices(input);
        if (!all) return NULL;
        AudioObjectID now = number(kAudioObjectSystemObject, chosen(input), kAudioObjectPropertyScopeGlobal);
        NSMutableString *out = [NSMutableString string];
        for (NSNumber *n in all) {
            AudioObjectID d = n.unsignedIntValue;
            [out appendFormat:@"%@\t%@\t%d\n", text(d, kAudioDevicePropertyDeviceUID), text(d, kAudioObjectPropertyName), d == now];
        }
        return strdup(out.UTF8String);
    }
}

// 0 done, 1 the device is not there any more, else Core Audio's error.
int mh_audio_set_default(int input, const char *uid) {
    @autoreleasepool {
        for (NSNumber *n in devices(input)) {
            AudioObjectID d = n.unsignedIntValue;
            if (![text(d, kAudioDevicePropertyDeviceUID) isEqualToString:@(uid)]) continue;
            AudioObjectPropertyAddress a = at(chosen(input), kAudioObjectPropertyScopeGlobal);
            return AudioObjectSetPropertyData(kAudioObjectSystemObject, &a, 0, NULL, sizeof d, &d);
        }
        return 1;
    }
}
