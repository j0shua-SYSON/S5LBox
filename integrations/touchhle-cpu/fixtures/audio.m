/* SPDX-License-Identifier: MIT */
#include <stdio.h>
#include <string.h>
#include <stdbool.h>
#include <stdint.h>
// Minimal public ABI declarations, like the other community-SDK fixtures.
typedef signed char BOOL;
#define NO 0
#define nil ((id)0)
typedef uint32_t UInt32;
typedef uint64_t UInt64;
typedef int32_t OSStatus;
typedef const void *CFURLRef;
typedef void *AudioFileID;
typedef void *AudioQueueRef;
typedef void *ExtAudioFileRef;
typedef struct { double mSampleRate; UInt32 mFormatID,mFormatFlags,mBytesPerPacket,mFramesPerPacket,mBytesPerFrame,mChannelsPerFrame,mBitsPerChannel,mReserved; } AudioStreamBasicDescription;
typedef struct { int64_t mStartOffset; UInt32 mVariableFramesInPacket,mDataByteSize; } AudioStreamPacketDescription;
typedef struct { UInt32 mAudioDataBytesCapacity; void *mAudioData; UInt32 mAudioDataByteSize; void *mUserData; UInt32 mPacketDescriptionCapacity; AudioStreamPacketDescription *mPacketDescriptions; UInt32 mPacketDescriptionCount; } AudioQueueBuffer;
typedef AudioQueueBuffer *AudioQueueBufferRef;
typedef struct { UInt32 mNumberChannels,mDataByteSize; void *data; } AudioBuffer;
typedef struct { UInt32 mNumberBuffers; AudioBuffer mBuffers[1]; } AudioBufferList;
enum { kAudioFileReadPermission=1, kAudioFormatMPEGLayer3=0x2e6d7033, kAudioFormatLinearPCM=0x6c70636d,
    kAudioFormatFlagIsSignedInteger=4, kAudioFormatFlagIsPacked=8, kAudioFilePropertyDataFormat=0x64666d74,
    kAudioFilePropertyAudioDataPacketCount=0x70636e74, kAudioFilePropertyPacketSizeUpperBound=0x706b7562,
    kExtAudioFileProperty_ClientDataFormat=0x63666d74,
    kExtAudioFileProperty_FileLengthFrames=0x2366726d, eofErr=-39 };
extern void *CFRunLoopGetCurrent(void);
extern id kCFRunLoopCommonModes, NSDefaultRunLoopMode;
extern OSStatus AudioFileOpenURL(CFURLRef,signed char,UInt32,AudioFileID *);
extern OSStatus AudioFileOpenWithCallbacks(void *,OSStatus (*)(void *,int64_t,UInt32,void *,UInt32 *),void *,int64_t (*)(void *),void *,UInt32,AudioFileID *);
extern OSStatus AudioFileGetProperty(AudioFileID,UInt32,UInt32 *,void *);
extern OSStatus AudioFileReadPackets(AudioFileID,bool,UInt32 *,AudioStreamPacketDescription *,int64_t,UInt32 *,void *);
extern OSStatus AudioFileReadPacketData(AudioFileID,bool,UInt32 *,AudioStreamPacketDescription *,int64_t,UInt32 *,void *);
extern OSStatus AudioFileClose(AudioFileID);
extern OSStatus AudioQueueNewOutput(const AudioStreamBasicDescription *,void (*)(void *,AudioQueueRef,AudioQueueBufferRef),void *,void *,id,UInt32,AudioQueueRef *);
extern OSStatus AudioQueueAllocateBufferWithPacketDescriptions(AudioQueueRef,UInt32,UInt32,AudioQueueBufferRef *);
extern OSStatus AudioQueueEnqueueBuffer(AudioQueueRef,AudioQueueBufferRef,UInt32,const AudioStreamPacketDescription *);
extern OSStatus AudioQueueStart(AudioQueueRef,const void *);
extern OSStatus AudioQueuePause(AudioQueueRef);
extern OSStatus AudioQueueReset(AudioQueueRef);
extern OSStatus AudioQueueStop(AudioQueueRef,bool);
extern OSStatus AudioQueueDispose(AudioQueueRef,bool);
extern OSStatus AudioQueueSetProperty(AudioQueueRef,UInt32,const void *,UInt32);
extern OSStatus AudioQueueGetPropertySize(AudioQueueRef,UInt32,UInt32 *);
extern OSStatus AudioQueueGetProperty(AudioQueueRef,UInt32,void *,UInt32 *);
extern OSStatus ExtAudioFileOpenURL(CFURLRef,ExtAudioFileRef *);
extern OSStatus ExtAudioFileGetProperty(ExtAudioFileRef,UInt32,UInt32 *,void *);
extern OSStatus ExtAudioFileSetProperty(ExtAudioFileRef,UInt32,UInt32,const void *);
extern OSStatus ExtAudioFileRead(ExtAudioFileRef,UInt32 *,AudioBufferList *);
extern OSStatus ExtAudioFileDispose(ExtAudioFileRef);
extern OSStatus AudioServicesCreateSystemSoundID(CFURLRef,UInt32 *);
extern OSStatus AudioServicesAddSystemSoundCompletion(UInt32,void *,id,void (*)(UInt32,void *),void *);
extern void AudioServicesRemoveSystemSoundCompletion(UInt32);
extern void AudioServicesPlaySystemSound(UInt32);
extern OSStatus AudioServicesDisposeSystemSoundID(UInt32);
__attribute__((objc_root_class)) @interface NSObject { Class isa; }
+ (id)new; + (id)alloc; - (void)release;
@end
@interface NSAutoreleasePool : NSObject - (void)drain; @end
@interface NSString : NSObject - (id)stringByAppendingPathComponent:(id)component; @end
extern NSString *NSTemporaryDirectory(void);
@interface NSMutableData : NSObject
+ (id)data; - (void)appendBytes:(const void *)bytes length:(unsigned)length;
- (const void *)bytes; - (unsigned)length;
- (BOOL)writeToFile:(id)path atomically:(BOOL)atomic;
@end
@interface NSURL : NSObject
+ (id)fileURLWithPath:(id)path;
+ (id)URLWithString:(id)string;
- (BOOL)isFileURL;
@end
@interface NSDate : NSObject + (id)dateWithTimeIntervalSinceNow:(double)interval; - (double)timeIntervalSinceNow; @end
@interface NSRunLoop : NSObject + (id)currentRunLoop; - (void)runUntilDate:(id)date; @end
@interface NSFileManager : NSObject + (id)defaultManager; - (BOOL)removeItemAtPath:(id)path error:(id *)error; @end
@interface AVAudioPlayer : NSObject
- (id)initWithContentsOfURL:(id)url error:(id *)error;
- (id)initWithData:(id)data error:(id *)error;
- (BOOL)prepareToPlay; - (BOOL)play; - (void)stop;
@end

static int failures, completions;
static int sound_completions;
static bool dispose_on_callback;
#define CHECK(x) do { if (!(x)) { printf("FAIL line %d: %s\n", __LINE__, #x); failures++; } } while (0)
static void completed(void *context, AudioQueueRef queue, AudioQueueBufferRef buffer) {
    (void)context; (void)queue; (void)buffer; completions++;
    if (dispose_on_callback) CHECK(AudioQueueDispose(queue, false) == 0);
}
static void sound_completed(UInt32 sound, void *context) {
    CHECK(context == &sound_completions);
    sound_completions++;
    AudioServicesRemoveSystemSoundCompletion(sound);
}
static void pump(double seconds) {
    NSDate *end = [NSDate dateWithTimeIntervalSinceNow:seconds];
    [[NSRunLoop currentRunLoop] runUntilDate:end];
}
typedef struct { const unsigned char *data; int64_t size; int mode, reads; } ReadContext;
static int64_t callback_size(void *ctx) { return ((ReadContext *)ctx)->size; }
static OSStatus callback_read(void *ctx,int64_t pos,UInt32 request,void *buffer,UInt32 *actual) {
    ReadContext *c=ctx; c->reads++;
    CHECK(request<=65536 && pos>=0 && pos<c->size);
    if (c->mode==1) return -1234;
    if (c->mode==2) { *actual=0; return 0; }
    if (c->mode==3) { *actual=request+1; return 0; }
    *actual=request>257 ? 257 : request;
    memcpy(buffer,c->data+pos,*actual);
    return c->mode==4 && pos+*actual==c->size ? eofErr : 0;
}
int main(void) {
    setbuf(stdout, NULL);
    puts("AUDIO fixture entered");
    NSAutoreleasePool *pool = [NSAutoreleasePool new];
    // Self-generated silent MPEG-1 Layer III frames: zero-length granules and
    // zero side information, alternating 128/160 kbps. No third-party media.
    NSMutableData *data = [NSMutableData data];
    unsigned char frame[522] = {0xff, 0xfb, 0x90, 0};
    for (int i = 0; i < 12; i++) {
        frame[2] = (i & 1) ? 0xa0 : 0x90;
        [data appendBytes:frame length:(i & 1) ? 522 : 417];
    }
    NSString *path = [NSTemporaryDirectory() stringByAppendingPathComponent:@"packet-fixture.mp3"];
    CHECK([data writeToFile:path atomically:NO]);
    NSURL *url = [NSURL fileURLWithPath:path];
    ReadContext input={[data bytes],[data length],0,0};
    AudioFileID callback_file=NULL;
    for (int mode=0; mode<5; mode++) {
        input.mode=mode; input.reads=0; callback_file=(void *)1;
        OSStatus status=AudioFileOpenWithCallbacks(&input,callback_read,NULL,callback_size,NULL,0,&callback_file);
        if (mode==0 || mode==4) {
            CHECK(status==0 && callback_file!=NULL && input.reads>1);
            CHECK(AudioFileClose(callback_file)==0);
        } else {
            CHECK(status==(mode==1 ? -1234 : mode==2 ? eofErr : -50) && callback_file==NULL);
        }
    }
    for (int bad=0; bad<3; bad++) {
        input.size=bad==0 ? 0 : bad==1 ? -1 : (1LL<<40);
        input.reads=0; callback_file=(void *)1;
        CHECK(AudioFileOpenWithCallbacks(&input,callback_read,NULL,callback_size,NULL,0,&callback_file)!=0);
        CHECK(callback_file==NULL && input.reads==0);
    }
    CHECK(AudioFileOpenWithCallbacks(&input,NULL,NULL,callback_size,NULL,0,&callback_file)==-50);
    CHECK(AudioFileOpenURL((CFURLRef)url,kAudioFileReadPermission,0,NULL)==-50);
    puts("AUDIO callback reads complete");
    AudioFileID file = NULL;
    NSURL *bare=[NSURL URLWithString:path];
    CHECK(![bare isFileURL]);
    CHECK(AudioFileOpenURL((CFURLRef)bare,kAudioFileReadPermission,0,&file)==0);
    if (file) CHECK(AudioFileClose(file)==0);
    file=NULL;
    CHECK(AudioFileOpenURL((CFURLRef)[NSURL URLWithString:@"//remote/audio.mp3"],kAudioFileReadPermission,0,&file)==-43);
    CHECK(file==NULL);
    CHECK(AudioFileOpenURL((CFURLRef)url, kAudioFileReadPermission, 0, &file) == 0);
    puts("AUDIO file opened");
    if (!file) return 1;
    AudioStreamBasicDescription format = {0}; UInt32 size = sizeof(format);
    CHECK(AudioFileGetProperty(file, kAudioFilePropertyDataFormat, &size, &format) == 0);
    CHECK(format.mFormatID == kAudioFormatMPEGLayer3 && format.mBytesPerPacket == 0);
    CHECK(format.mFramesPerPacket == 1152 && format.mSampleRate == 44100 && format.mChannelsPerFrame == 2);
    UInt64 total = 0; size = sizeof(total);
    CHECK(AudioFileGetProperty(file, kAudioFilePropertyAudioDataPacketCount, &size, &total) == 0 && total == 12);
    UInt32 maximum = 0; size = sizeof(maximum);
    CHECK(AudioFileGetProperty(file, kAudioFilePropertyPacketSizeUpperBound, &size, &maximum) == 0 && maximum == 522);
    unsigned char bytes[6000]; memset(bytes, 0xa5, sizeof(bytes));
    AudioStreamPacketDescription descriptions[12];
    UInt32 count = 12, length = 500;
    CHECK(AudioFileReadPacketData(file, false, &length, descriptions, 0, &count, bytes) == 0);
    CHECK(count == 1 && length == 417 && bytes[417] == 0xa5);
    CHECK(descriptions[0].mStartOffset == 0 && descriptions[0].mDataByteSize == 417 && descriptions[0].mVariableFramesInPacket == 0);
    count = 12; length = 0;
    CHECK(AudioFileReadPackets(file, false, &length, descriptions, 0, &count, bytes) == 0);
    CHECK(count == 12 && length == 5634 && descriptions[1].mStartOffset == 417 && descriptions[1].mDataByteSize == 522);
    count = 2; length = sizeof(bytes);
    CHECK(AudioFileReadPacketData(file, false, &length, descriptions, 11, &count, bytes) == eofErr);
    CHECK(count == 1 && length == 522);
    count = 1; length = sizeof(bytes);
    CHECK(AudioFileReadPacketData(file, false, &length, descriptions, 12, &count, bytes) == eofErr && count == 0 && length == 0);

    AudioQueueRef queue = NULL;
    puts("AUDIO packet reads complete");
    CHECK(AudioQueueNewOutput(&format, completed, NULL, CFRunLoopGetCurrent(), kCFRunLoopCommonModes, 0, &queue) == 0);
    AudioQueueBufferRef buffers[2];
    for (int i = 0; i < 2; i++) {
        CHECK(AudioQueueAllocateBufferWithPacketDescriptions(queue, 3000, 6, &buffers[i]) == 0);
        CHECK(buffers[i]->mPacketDescriptionCapacity == 6 && buffers[i]->mPacketDescriptions != NULL);
        count = 6; length = 3000;
        CHECK(AudioFileReadPacketData(file, false, &length, buffers[i]->mPacketDescriptions, i * 6, &count, buffers[i]->mAudioData) == 0);
        buffers[i]->mAudioDataByteSize = length;
        buffers[i]->mPacketDescriptionCount = count;
        CHECK(AudioQueueEnqueueBuffer(queue, buffers[i], 0, NULL) == 0);
        CHECK(AudioQueueEnqueueBuffer(queue, buffers[i], 0, NULL) != 0);
    }
    CHECK(AudioQueueStart(queue, NULL) == 0);
    CHECK(AudioQueuePause(queue) == 0);
    pump(0.1); CHECK(completions == 0);
    CHECK(AudioQueueStart(queue, NULL) == 0);
    pump(0.7); CHECK(completions == 2);
    CHECK(AudioQueueReset(queue) == 0);
    CHECK(AudioQueueEnqueueBuffer(queue, buffers[0], 0, NULL) == 0);
    CHECK(AudioQueueStart(queue, NULL) == 0);
    pump(0.4); CHECK(completions == 3);
    CHECK(AudioQueueStop(queue, true) == 0);
    CHECK(AudioQueueDispose(queue, true) == 0);
    puts("AUDIO queue playback complete");

    // Disposal can be requested during playback or from an output callback.
    // The caller may free its context immediately: no later callback is legal.
    for (int scenario=0; scenario<3; scenario++) {
        CHECK(AudioQueueNewOutput(&format,completed,NULL,CFRunLoopGetCurrent(),kCFRunLoopCommonModes,0,&queue)==0);
        for (int i=0; i<2; i++) {
            CHECK(AudioQueueAllocateBufferWithPacketDescriptions(queue,3000,6,&buffers[i])==0);
            count=6; length=3000;
            CHECK(AudioFileReadPacketData(file,false,&length,buffers[i]->mPacketDescriptions,i*6,&count,buffers[i]->mAudioData)==0);
            buffers[i]->mAudioDataByteSize=length;
            buffers[i]->mPacketDescriptionCount=count;
            CHECK(AudioQueueEnqueueBuffer(queue,buffers[i],0,NULL)==0);
        }
        int before=completions;
        dispose_on_callback=scenario==1;
        if (scenario!=2) CHECK(AudioQueueStart(queue,NULL)==0);
        if (!dispose_on_callback) CHECK(AudioQueueDispose(queue,false)==0);
        pump(0.7);
        CHECK(completions==before+(dispose_on_callback ? 1 : 0));
        dispose_on_callback=false;
        pump(0.1);
        CHECK(completions==before+(scenario==1 ? 1 : 0));
    }
    puts("AUDIO asynchronous disposal complete");

    ExtAudioFileRef ext = NULL;
    CHECK(ExtAudioFileOpenURL((CFURLRef)url, &ext) == 0);
    int64_t frameCount = -1;
    size = 4;
    CHECK(ExtAudioFileGetProperty(ext,kExtAudioFileProperty_FileLengthFrames,&size,&frameCount)==-66562);
    CHECK(frameCount==-1);
    size = sizeof(frameCount);
    CHECK(ExtAudioFileGetProperty(ext,kExtAudioFileProperty_FileLengthFrames,&size,&frameCount)==0);
    CHECK(size==sizeof(frameCount) && frameCount==12*1152);
    AudioStreamBasicDescription pcm = {44100, kAudioFormatLinearPCM, kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked, 4, 1, 4, 2, 16, 0};
    CHECK(ExtAudioFileSetProperty(ext, kExtAudioFileProperty_ClientDataFormat, sizeof(pcm), &pcm) == 0);
    unsigned char samples[60000];
    AudioBufferList output = {1, {{2, sizeof(samples), samples}}};
    UInt32 frames = 15000;
    CHECK(ExtAudioFileRead(ext, &frames, &output) == 0 && frames == 12 * 1152);
    CHECK(output.mBuffers[0].mDataByteSize == frames * 4);
    frames = 10; output.mBuffers[0].mDataByteSize = sizeof(samples);
    CHECK(ExtAudioFileRead(ext, &frames, &output) == 0 && frames == 0);
    CHECK(ExtAudioFileDispose(ext) == 0);
    puts("AUDIO extended decode complete");
    UInt32 sound = 0;
    CHECK(AudioServicesCreateSystemSoundID((CFURLRef)url, &sound) == 0);
    CHECK(AudioServicesAddSystemSoundCompletion(sound, NULL, nil, sound_completed, &sound_completions) == 0);
    AudioServicesPlaySystemSound(sound);
    CHECK(sound_completions == 0);
    pump(0.7); CHECK(sound_completions == 1);
    AudioServicesPlaySystemSound(sound);
    pump(0.7); CHECK(sound_completions == 1);
    CHECK(AudioServicesDisposeSystemSoundID(sound) == 0);
    id playbackError = (id)0x10;
    AVAudioPlayer *player = [[AVAudioPlayer alloc] initWithContentsOfURL:url error:&playbackError];
    CHECK(playbackError==nil);
    CHECK(player != nil && [player prepareToPlay] && [player play]);
    pump(0.7); [player stop]; [player release];
    playbackError = (id)0x10;
    player = [[AVAudioPlayer alloc] initWithData:data error:&playbackError];
    CHECK(player!=nil && playbackError==nil);
    [player release];
    CHECK(AudioFileClose(file) == 0);
    [[NSFileManager defaultManager] removeItemAtPath:path error:NULL];
    CHECK([[AVAudioPlayer alloc] initWithContentsOfURL:url error:NULL] == nil);
    CHECK([[AVAudioPlayer alloc] initWithData:[NSMutableData data] error:NULL] == nil);
    // MPEG-2 uses 576-frame packets, and this stream also exercises ID3 removal
    // and mono decoding at the lower sample rate used by older game music.
    data = [NSMutableData data];
    unsigned char tag[10] = {'I','D','3',4,0,0,0,0,0,0};
    [data appendBytes:tag length:sizeof(tag)];
    unsigned char low[208] = {0xff,0xf3,0x80,0xc0};
    for (int i=0; i<12; i++) [data appendBytes:low length:sizeof(low)];
    CHECK([data writeToFile:path atomically:NO]);
    CHECK(AudioFileOpenURL((CFURLRef)url,kAudioFileReadPermission,0,&file)==0);
    size=sizeof(format);
    CHECK(AudioFileGetProperty(file,kAudioFilePropertyDataFormat,&size,&format)==0);
    CHECK(format.mFormatID==kAudioFormatMPEGLayer3 && format.mFramesPerPacket==576 && format.mSampleRate==22050 && format.mChannelsPerFrame==1);
    CHECK(AudioFileClose(file)==0);
    CHECK(ExtAudioFileOpenURL((CFURLRef)url,&ext)==0);
    size=sizeof(frameCount);
    CHECK(ExtAudioFileGetProperty(ext,kExtAudioFileProperty_FileLengthFrames,&size,&frameCount)==0);
    CHECK(frameCount==12*576);
    pcm.mSampleRate=22050; pcm.mChannelsPerFrame=1; pcm.mBytesPerPacket=2; pcm.mBytesPerFrame=2;
    CHECK(ExtAudioFileSetProperty(ext,kExtAudioFileProperty_ClientDataFormat,sizeof(pcm),&pcm)==0);
    frames=15000; output.mBuffers[0].mDataByteSize=sizeof(samples);
    CHECK(ExtAudioFileRead(ext,&frames,&output)==0 && frames==12*576);
    CHECK(output.mBuffers[0].mDataByteSize==frames*2);
    CHECK(ExtAudioFileDispose(ext)==0);
    [[NSFileManager defaultManager] removeItemAtPath:path error:NULL];
    // A stereo AAC-LC channel pair with zero spectral coefficients. Raw
    // access units require packet descriptions and a decoder configuration.
    static const unsigned char silent[] = {0x21,0x10,0x04,0x60,0x8c,0x1c};
    static const unsigned char config[] = {0x12,0x10};
    const UInt32 cookie = 0x61716d63;
    AudioStreamBasicDescription aac = {44100,0x61616320,2,0,1024,0,2,0,0};
    int initial = completions;
    CHECK(AudioQueueNewOutput(&aac,completed,NULL,CFRunLoopGetCurrent(),kCFRunLoopCommonModes,0,&queue)==0);
    CHECK(AudioQueueSetProperty(queue,cookie,config,1)!=0);
    CHECK(AudioQueueSetProperty(queue,cookie,config,sizeof(config))==0);
    size=0;
    CHECK(AudioQueueGetPropertySize(queue,cookie,&size)==0 && size==sizeof(config));
    unsigned char actual[2]={0};
    CHECK(AudioQueueGetProperty(queue,cookie,actual,&size)==0 && !memcmp(actual,config,sizeof(config)));
    for (int i=0;i<2;i++) {
        CHECK(AudioQueueAllocateBufferWithPacketDescriptions(queue,24,4,&buffers[i])==0);
        for (int p=0;p<4;p++) {
            memcpy((unsigned char *)buffers[i]->mAudioData+p*sizeof(silent),silent,sizeof(silent));
            buffers[i]->mPacketDescriptions[p]=(AudioStreamPacketDescription){p*sizeof(silent),0,sizeof(silent)};
        }
        buffers[i]->mAudioDataByteSize=24;
        CHECK(AudioQueueEnqueueBuffer(queue,buffers[i],0,NULL)!=0);
        buffers[i]->mPacketDescriptionCount=4;
        CHECK(AudioQueueEnqueueBuffer(queue,buffers[i],0,NULL)==0);
    }
    CHECK(AudioQueueStart(queue,NULL)==0);
    pump(0.55);
    CHECK(completions==initial+2);
    CHECK(AudioQueueDispose(queue,true)==0);
    printf("S5LBOX-HLE-AUDIO %s failures=%d\n", failures ? "FAIL" : "PASS", failures);
    [pool drain]; return failures ? 1 : 0;
}
