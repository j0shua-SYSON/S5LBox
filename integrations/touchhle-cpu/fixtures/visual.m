/* Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 * Tiny ARMv6 UIKit app. Public API declarations are kept here so the community
 * SDK can build the test without distributing Apple headers or firmware. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
typedef signed char BOOL;
typedef id (*IMP)(id,SEL,...);
extern SEL sel_getUid(const char *name);
extern SEL sel_registerName(const char *name);
extern const char *sel_getName(SEL);
extern BOOL sel_isEqual(SEL,SEL);
typedef void *Method;
extern Method class_getInstanceMethod(Class,SEL);
extern Method *class_copyMethodList(Class,unsigned *);
extern BOOL class_respondsToSelector(Class,SEL);
extern Method class_getClassMethod(Class,SEL);
extern BOOL class_addMethod(Class,SEL,IMP,const char *);
extern IMP class_replaceMethod(Class,SEL,IMP,const char *);
extern IMP method_getImplementation(Method);
extern SEL method_getName(Method);
extern const char *method_getTypeEncoding(Method);
extern unsigned method_getNumberOfArguments(Method);
extern void method_getArgumentType(Method,unsigned,char *,unsigned);
extern void method_getReturnType(Method,char *,unsigned);
extern IMP method_setImplementation(Method,IMP);
extern void method_exchangeImplementations(Method,Method);
typedef void *Ivar;
extern Ivar class_getInstanceVariable(Class,const char *);
extern Ivar *class_copyIvarList(Class,unsigned *);
extern const char *ivar_getName(Ivar);
extern const char *ivar_getTypeEncoding(Ivar);
extern int ivar_getOffset(Ivar);
extern id object_getIvar(id,Ivar);
extern void object_setIvar(id,Ivar,id);
extern id NSCopyObject(id,unsigned,void *);
extern id NSAllocateObject(id,unsigned,void *);
typedef struct CGPoint { float x,y; } CGPoint;
typedef struct CGSize { float width,height; } CGSize;
typedef struct CGRect { CGPoint origin; CGSize size; } CGRect;
typedef struct UIEdgeInsets { float top,left,bottom,right; } UIEdgeInsets;
extern const UIEdgeInsets UIEdgeInsetsZero;
extern id CGPointCreateDictionaryRepresentation(CGPoint);
extern id CGSizeCreateDictionaryRepresentation(CGSize);
extern id CGRectCreateDictionaryRepresentation(CGRect);
extern _Bool CGPointMakeWithDictionaryRepresentation(id,CGPoint *);
extern _Bool CGSizeMakeWithDictionaryRepresentation(id,CGSize *);
extern _Bool CGRectMakeWithDictionaryRepresentation(id,CGRect *);
extern void CGRectDivide(CGRect,CGRect *,CGRect *,float,unsigned);
extern id ABAddressBookCreate(void);
extern int ABAddressBookGetPersonCount(id);
extern int ABAddressBookGetGroupCount(id);
extern id ABAddressBookCopyArrayOfAllPeople(id);
extern id ABAddressBookCopyArrayOfAllGroups(id);
extern _Bool ABAddressBookHasUnsavedChanges(id);
@interface UIScreenMode
- (CGSize)size;
- (float)pixelAspectRatio;
@end
@interface UIScreen
+ (id)mainScreen;
- (id)currentMode;
- (id)preferredMode;
- (id)availableModes;
- (void)setCurrentMode:(id)mode;
- (CGRect)bounds;
@end
__attribute__((objc_root_class)) @interface NSObject { Class isa; }
+ (id)alloc;
+ (Class)class;
+ (void)load;
+ (IMP)methodForSelector:(SEL)selector;
+ (IMP)instanceMethodForSelector:(SEL)selector;
- (id)init;
- (id)retain;
- (id)autorelease;
- (id)copy;
- (id)mutableCopy;
- (void)release;
- (void)dealloc;
- (unsigned)retainCount;
- (id)description;
- (id)debugDescription;
- (BOOL)isProxy;
- (id)valueForKey:(id)key;
- (id)valueForKeyPath:(id)path;
- (id)valueForUndefinedKey:(id)key;
- (void)setValue:(id)value forKey:(id)key;
- (void)setValuesForKeysWithDictionary:(id)values;
- (void)setValue:(id)value forKeyPath:(id)path;
- (void)setValue:(id)value forUndefinedKey:(id)key;
- (void)setNilValueForKey:(id)key;
+ (BOOL)accessInstanceVariablesDirectly;
- (void)performSelector:(SEL)selector withObject:(id)object afterDelay:(double)delay;
- (void)performSelector:(SEL)selector onThread:(id)thread withObject:(id)object waitUntilDone:(BOOL)wait;
+ (void)performSelector:(SEL)selector onThread:(id)thread withObject:(id)object waitUntilDone:(BOOL)wait;
+ (void)cancelPreviousPerformRequestsWithTarget:(id)target;
- (IMP)methodForSelector:(SEL)selector;
- (id)methodSignatureForSelector:(SEL)selector;
@end
@interface NSAutoreleasePool : NSObject @end
@interface RuntimeBase : NSObject { @public int count; id object; }
+ (int)classAnswer;
- (double)convert:(double)value previous:(int *)previous;
@property(nonatomic,readonly) int first;
- (int)second;
@end
@implementation RuntimeBase
- (double)convert:(double)value previous:(int *)previous { return value+*previous; }
+ (int)classAnswer { return 3; }
- (int)first { return 11; }
- (int)second { return 22; }
@end
@interface RuntimeChild : RuntimeBase { @public unsigned short flag; } @end
@implementation RuntimeChild @end
static unsigned rawCopyAllocations,rawCopyInitializations,rawCopyDeallocations;
@interface RawCopyProbe : RuntimeChild { @public double fraction; unsigned char bytes[9]; }
@end
@implementation RawCopyProbe
+ (id)alloc { rawCopyAllocations++; return [super alloc]; }
- (id)init { rawCopyInitializations++; return [super init]; }
- (void)dealloc { rawCopyDeallocations++; [super dealloc]; }
@end
@interface StructureBase : NSObject
- (CGRect)rectangle:(int)value;
@end
@implementation StructureBase
- (CGRect)rectangle:(int)value { return (CGRect){{value, 2}, {3, 4}}; }
@end
@interface StructureChild : StructureBase @end
@implementation StructureChild
- (CGRect)rectangle:(int)value {
    CGRect result=[super rectangle:value];
    result.origin.y+=10;
    return result;
}
@end
@interface NSUndoManager : NSObject
- (void)registerUndoWithTarget:(id)target selector:(SEL)selector object:(id)object;
- (void)beginUndoGrouping;
- (void)endUndoGrouping;
- (void)undo;
- (void)redo;
- (BOOL)canUndo;
- (BOOL)canRedo;
- (void)removeAllActionsWithTarget:(id)target;
- (void)disableUndoRegistration;
- (void)enableUndoRegistration;
@end
@interface EditProbe : NSObject { @public NSUndoManager *history; id value; }
- (void)update:(id)replacement;
@end
@implementation EditProbe
- (void)update:(id)replacement {
    [history registerUndoWithTarget:self selector:@selector(update:) object:value];
    value=replacement;
}
@end
@interface NSProxy : NSObject @end
@interface ProxyProbe : NSProxy @end
@implementation ProxyProbe @end
extern unsigned if_nametoindex(const char *);
extern int pthread_atfork(void (*)(void), void (*)(void), void (*)(void));
extern id CFRunLoopTimerCreate(id,double,double,unsigned,int,void (*)(id,void *),void *);
extern int CFRunLoopTimerGetOrder(id);
extern void CFRunLoopTimerInvalidate(id);
extern void CFRelease(id);
static unsigned firedTimer, timerRetains, timerReleases;
static void timerTick(id timer,void *context) { if (timer && context==&firedTimer) firedTimer++; }
static void *timerKeep(void *p) { timerRetains++; return p; }
static void timerDrop(void *p) { if (p==&firedTimer) timerReleases++; }
@interface NSObject (TimerFire)
- (void)fire;
- (void)drain;
@end
static unsigned dispatch_compatibility_smoke(void) {
    unsigned failures=0;
    StructureChild *child=[[StructureChild alloc] init];
    CGRect r=[child rectangle:13];
    failures+=r.origin.x!=13 || r.origin.y!=12 || r.size.width!=3 || r.size.height!=4;
    [child release];
    id proxy=[ProxyProbe alloc];
    failures+=![proxy isProxy];
    [proxy release];
    EditProbe *edit=[[EditProbe alloc] init];
    NSUndoManager *history=edit->history=[[NSUndoManager alloc] init];
    id expected=@"beta";
    [history beginUndoGrouping];
    [edit update:@"alpha"]; [edit update:expected]; [history endUndoGrouping];
    failures+=![history canUndo] || [history canRedo];
    [history undo];
    failures+=edit->value!=0 || ![history canRedo] || [history canUndo];
    [history redo];
    failures+=edit->value!=expected || [history canRedo] || ![history canUndo];
    [history removeAllActionsWithTarget:edit];
    [history disableUndoRegistration]; [edit update:@"gamma"]; [history enableUndoRegistration];
    failures+=[history canUndo];
    [history release]; [edit release];
    failures+=if_nametoindex("en0")!=0 || pthread_atfork(0,0,0)!=0;
    id pool=[[NSAutoreleasePool alloc] init];
    struct {int version; void *info; void *(*retain)(void *); void (*release)(void *); void *describe;} context={0,&firedTimer,timerKeep,timerDrop,0};
    id timer=CFRunLoopTimerCreate(0,0,1,0,1,timerTick,&context);
    [pool release];
    failures+=CFRunLoopTimerGetOrder(timer)!=1 || timerRetains!=1 || timerReleases!=0;
    [timer fire];
    CFRunLoopTimerInvalidate(timer); CFRelease(timer);
    failures+=firedTimer!=1 || timerReleases!=1;
    printf("S5LBOX-HLE-DISPATCH %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned object_copy_smoke(void) {
    unsigned failures=0;
    failures+=dispatch_compatibility_smoke();
    RawCopyProbe *source=[[RawCopyProbe alloc] init];
    id token=[[NSObject alloc] init];
    source->count=-57; source->object=token; source->flag=0x1234; source->fraction=1.25;
    for (unsigned i=0;i<sizeof(source->bytes);i++) source->bytes[i]=(unsigned char)(7+i);
    [source retain];
    RawCopyProbe *copy=NSCopyObject(source,0,NULL);
    failures += !copy || source==copy || rawCopyAllocations!=1 || rawCopyInitializations!=1;
    failures += [copy first]!=11 || copy->count!=-57 || copy->object!=token || copy->flag!=0x1234;
    failures += copy->fraction!=1.25 || memcmp(copy->bytes,source->bytes,sizeof(copy->bytes))!=0;
    failures += [copy retainCount]!=1 || [source retainCount]!=2 || [token retainCount]!=1;
    copy->count=99; copy->bytes[0]=0;
    failures += source->count!=-57 || source->bytes[0]!=7;
    [source release]; [source release];
    failures += rawCopyDeallocations!=1 || [copy first]!=11 || copy->object!=token;
    [copy release];
    failures += rawCopyDeallocations!=2 || [token retainCount]!=1;
    [token release];
    failures += NSCopyObject(0,0,NULL)!=0;
    RawCopyProbe *clean=NSAllocateObject([RawCopyProbe class],12,NULL);
    failures += !clean || clean->count!=0 || clean->object!=0 || clean->flag!=0;
    failures += rawCopyAllocations!=1 || rawCopyInitializations!=1;
    [clean release];
    failures += rawCopyDeallocations!=3;
    printf("S5LBOX-HLE-OBJECT-COPY %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static int replacementMethod(id self,SEL selector) { (void)self; (void)selector; return 77; }

#if __has_warning("-Wcast-function-type-mismatch")
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wcast-function-type-mismatch"
#endif
extern const char *class_getName(Class);
extern const char *object_getClassName(id);
typedef void *Property;
extern Property *class_copyPropertyList(Class,unsigned *);
extern Property class_getProperty(Class,const char *);
extern const char *property_getName(Property);
extern const char *property_getAttributes(Property);
extern int objc_getClassList(Class *,int);
static unsigned methods_smoke(void) {
    unsigned failures=0;
    RuntimeBase *base=[[RuntimeBase alloc] init];
    RuntimeChild *child=[[RuntimeChild alloc] init];
    const char *className=object_getClassName(child);
    failures += !className || strcmp(className,"RuntimeChild") || className!=class_getName([RuntimeChild class]);
    failures += strcmp(object_getClassName(0),"nil") || strcmp(object_getClassName([NSObject class]),"NSObject");
    Class classes[2]={0,0};
    int total=objc_getClassList(NULL,0);
    failures += total<2 || objc_getClassList(classes,1)!=total || !classes[0] || classes[1]!=0;
    unsigned countProperties=4;
    Property *properties=class_copyPropertyList([RuntimeBase class],&countProperties);
    Property firstProperty=class_getProperty([RuntimeChild class],"first");
    failures += !firstProperty || countProperties!=1 || !properties || properties[0]!=firstProperty || properties[1]!=0;
    failures += !firstProperty || strcmp(property_getName(firstProperty),"first") || strncmp(property_getAttributes(firstProperty),"Ti,",3);
    free(properties);
    properties=class_copyPropertyList([RuntimeChild class],&countProperties);
    failures += properties!=NULL || countProperties!=0 || class_getProperty([RuntimeChild class],"other")!=0;
    failures += property_getName(NULL)!=NULL || property_getAttributes(NULL)!=NULL;
    Method first=class_getInstanceMethod([RuntimeBase class],@selector(first));
    Method second=class_getInstanceMethod([RuntimeBase class],@selector(second));
    failures += !first || !second || first==second;
    failures += first!=class_getInstanceMethod([RuntimeChild class],@selector(first));
    failures += !class_respondsToSelector([RuntimeChild class],@selector(first));
    failures += class_respondsToSelector([RuntimeChild class],@selector(missingMethod));
    failures += class_respondsToSelector(NULL,@selector(first));
    Method convert=class_getInstanceMethod([RuntimeChild class],@selector(convert:previous:));
    failures += method_getNumberOfArguments(first)!=2 || method_getNumberOfArguments(convert)!=4;
    unsigned countMethods=0,foundConvert=0;
    Method *own=class_copyMethodList([RuntimeBase class],&countMethods);
    failures += !own || countMethods<3 || own[countMethods]!=NULL;
    for (unsigned i=0;i<countMethods;i++) {
        SEL name=method_getName(own[i]);
        if (sel_isEqual(name,@selector(convert:previous:))) {
            foundConvert++;
            failures += own[i]!=convert || strcmp(sel_getName(name),"convert:previous:")!=0;
        }
    }
    free(own); failures += foundConvert!=1;
    own=class_copyMethodList([RuntimeChild class],&countMethods);
    for (unsigned i=0;i<countMethods;i++) failures += own[i]==convert;
    free(own);
    char type[8]={0};
    method_getReturnType(convert,type,sizeof(type)); failures += strcmp(type,"d")!=0;
    method_getArgumentType(convert,2,type,sizeof(type)); failures += strcmp(type,"d")!=0;
    method_getArgumentType(convert,3,type,sizeof(type)); failures += strcmp(type,"^i")!=0;
    method_getArgumentType(convert,4,type,sizeof(type)); failures += type[0]!=0;
    type[1]='x'; method_getArgumentType(convert,3,type,1);
    failures += type[0]!='^' || type[1]!='x';
    failures += method_getName(first)!=@selector(first);
    failures += !method_getTypeEncoding(first) || method_getTypeEncoding(first)[0]!='i';
    failures += class_getInstanceMethod([RuntimeBase class],@selector(missingMethod))!=NULL;
    Method factory=class_getClassMethod([RuntimeBase class],@selector(classAnswer));
    failures += !factory;
    failures += ((int (*)(id,SEL))method_getImplementation(factory))([RuntimeBase class],@selector(classAnswer))!=3;
    IMP original=method_getImplementation(first);
    method_exchangeImplementations(first,second);
    failures += [base first]!=22 || [child first]!=22 || [base second]!=11;
    failures += ((int (*)(id,SEL))original)(base,@selector(first))!=11;
    method_exchangeImplementations(first,second);
    failures += !class_addMethod([RuntimeChild class],@selector(first),(IMP)replacementMethod,method_getTypeEncoding(first));
    failures += class_addMethod([RuntimeChild class],@selector(first),original,"i@:");
    failures += [base first]!=11 || [child first]!=77;
    Method override=class_getInstanceMethod([RuntimeChild class],@selector(first));
    failures += override==first;
    method_setImplementation(override,original);
    failures += [child first]!=11;
    IMP previous=class_replaceMethod([RuntimeChild class],@selector(first),(IMP)replacementMethod,NULL);
    failures += previous!=original || [child first]!=77;
    // A host method's returned IMP must remain callable after replacement.
    Method description=class_getInstanceMethod([NSObject class],@selector(class));
    IMP host=method_getImplementation(description);
    failures += !host;
    method_setImplementation(description,(IMP)replacementMethod);
    failures += ((Class (*)(id,SEL))host)(base,@selector(class))!=[RuntimeBase class];
    method_setImplementation(description,host);
    Ivar count=class_getInstanceVariable([RuntimeBase class],"count");
    Ivar object=class_getInstanceVariable([RuntimeChild class],"object");
    failures += !count || !object || count!=class_getInstanceVariable([RuntimeChild class],"count");
    failures += class_getInstanceVariable([RuntimeBase class],"flag")!=NULL;
    failures += class_getInstanceVariable(0,"count")!=NULL || class_getInstanceVariable([RuntimeBase class],0)!=NULL;
    failures += strcmp(ivar_getName(count),"count") || strcmp(ivar_getTypeEncoding(count),"i");
    failures += strcmp(ivar_getTypeEncoding(object),"@");
    failures += ivar_getOffset(count)!=(char *)&base->count-(char *)base;
    base->count=123;
    failures += *(int *)((char *)base+ivar_getOffset(count))!=123;
    object_setIvar(child,object,base);
    failures += child->object!=base || object_getIvar(child,object)!=base || [base retainCount]!=1;
    object_setIvar(child,object,0);
    failures += object_getIvar(child,object)!=0 || object_getIvar(0,object)!=0;
    unsigned fields=99;
    Ivar *list=class_copyIvarList([RuntimeBase class],&fields);
    failures += !list || fields!=2 || list[2]!=NULL || list[0]!=count;
    free(list);
    list=class_copyIvarList([RuntimeChild class],&fields);
    failures += !list || fields!=1 || list[1]!=NULL || strcmp(ivar_getName(list[0]),"flag");
    free(list);
    failures += class_copyIvarList(0,&fields)!=NULL || fields!=0;
    [base release]; [child release];
    return failures;
}
#if __has_warning("-Wcast-function-type-mismatch")
#pragma clang diagnostic pop
#endif
typedef struct { unsigned w[5]; } NSDecimal;
@interface NSNumber : NSObject
- (NSDecimal)decimalValue;
- (id)stringValue;
+ (id)numberWithBool:(BOOL)value;
+ (id)numberWithInt:(int)value;
+ (id)numberWithDouble:(double)value;
+ (id)numberWithFloat:(float)value;
+ (id)numberWithShort:(short)value;
+ (id)numberWithUnsignedShort:(unsigned short)value;
+ (id)numberWithUnsignedInt:(unsigned)value;
+ (id)numberWithChar:(signed char)value;
+ (id)numberWithUnsignedLong:(unsigned long)value;
+ (id)numberWithLongLong:(long long)value;
+ (id)numberWithUnsignedLongLong:(unsigned long long)value;
- (id)initWithUnsignedLong:(unsigned long)value;
- (unsigned long)unsignedLongValue;
- (unsigned long long)unsignedLongLongValue;
- (long)longValue;
- (double)doubleValue;
- (long long)longLongValue;
@end
typedef struct { float m[16]; } Transform3D;
extern const Transform3D CATransform3DIdentity;
extern _Bool CATransform3DIsIdentity(Transform3D);
extern _Bool CATransform3DIsAffine(Transform3D);
extern _Bool CATransform3DEqualToTransform(Transform3D,Transform3D);
extern Transform3D CATransform3DMakeTranslation(float,float,float);
extern Transform3D CATransform3DMakeScale(float,float,float);
extern Transform3D CATransform3DConcat(Transform3D,Transform3D);
extern Transform3D CATransform3DScale(Transform3D,float,float,float);
extern Transform3D CATransform3DRotate(Transform3D,float,float,float,float);
@interface NSValue : NSObject
+ (id)value:(const void *)bytes withObjCType:(const char *)ty;
+ (id)valueWithBytes:(const void *)bytes objCType:(const char *)ty;
- (const char *)objCType;
- (void)getValue:(void *)bytes;
- (BOOL)isEqualToValue:(id)other;
+ (id)valueWithCATransform3D:(Transform3D)value;
- (Transform3D)CATransform3DValue;
+ (id)valueWithCGPoint:(CGPoint)point;
- (CGPoint)CGPointValue;
@end
@interface NSString : NSObject
- (long long)longLongValue;
- (int)intValue;
- (NSDecimal)decimalValue;
+ (id)stringWithFormat:(id)format, ...;
+ (id)stringWithContentsOfURL:(id)url;
- (id)initWithContentsOfURL:(id)url;
- (id)initWithContentsOfURL:(id)url encoding:(unsigned)encoding error:(id *)error;
+ (id)stringWithString:(id)text;
+ (id)stringWithUTF8String:(const char *)text;
- (const char *)UTF8String;
- (BOOL)isEqualToString:(id)other;
- (id)stringByAppendingPathComponent:(id)component;
@end
@interface NSMutableString : NSString
- (void)setString:(id)text;
- (void)appendString:(id)text;
@end
@interface NSEnumerator : NSObject
- (id)nextObject;
@end
@interface NSDictionary : NSObject
- (NSEnumerator *)keyEnumerator;
+ (id)dictionaryWithDictionary:(id)source;
- (id)initWithDictionary:(id)source;
- (unsigned)count;
+ (id)dictionary;
+ (id)dictionaryWithObject:(id)value forKey:(id)key;
+ (id)dictionaryWithObjectsAndKeys:(id)first,...;
- (id)objectForKey:(id)key;
@end
@interface NSMutableDictionary : NSDictionary @end
extern const unsigned kCFTypeDictionaryKeyCallBacks[], kCFTypeDictionaryValueCallBacks[];
extern id CFDictionaryCreateMutable(id,int,const void *,const void *);
extern id CFDictionaryCreate(id,const id *,const id *,int,const void *,const void *);
extern void CFDictionarySetValue(id,id,id);
extern void CFDictionaryAddValue(id,id,id);
extern _Bool CFDictionaryGetValueIfPresent(id,id,id *);
extern _Bool CFDictionaryContainsKey(id,id);
extern void CFDictionaryApplyFunction(id,void (*)(const void *,const void *,void *),void *);
typedef struct { NSDictionary *dict; unsigned count,errors; } DictionaryVisits;
static void visitPair(const void *key,const void *value,void *context) {
    DictionaryVisits *visits=context;
    visits->count++;
    visits->errors+=!key || !value || [visits->dict objectForKey:(id)key]!=(id)value;
}
@interface NSNull : NSObject
- (id)initWithCoder:(id)coder;
+ (id)null;
@end
@interface NSTimeZone : NSObject
- (id)description;
+ (id)systemTimeZone;
+ (id)defaultTimeZone;
+ (id)localTimeZone;
+ (id)timeZoneForSecondsFromGMT:(int)offset;
+ (id)timeZoneWithName:(id)name;
+ (void)setDefaultTimeZone:(id)zone;
- (int)secondsFromGMTForDate:(id)date;
- (id)name;
@end
extern id NSGregorianCalendar;
@interface NSCalendar : NSObject
+ (id)currentCalendar;
- (id)initWithCalendarIdentifier:(id)name;
- (id)calendarIdentifier;
- (id)timeZone;
- (void)setTimeZone:(id)zone;
- (id)components:(unsigned)units fromDate:(id)date;
- (id)dateFromComponents:(id)parts;
- (id)dateByAddingComponents:(id)parts toDate:(id)date options:(unsigned)options;
@end
@interface NSDateComponents : NSObject
- (int)year;
- (int)month;
- (int)day;
- (int)weekday;
- (int)hour;
- (int)minute;
- (void)setYear:(int)value;
- (void)setMonth:(int)value;
- (void)setDay:(int)value;
@end
extern void CFRelease(id obj);
extern unsigned CFGetTypeID(id);
extern unsigned CFDateGetTypeID(void);
extern unsigned CFDateFormatterGetTypeID(void);
extern id CFDateCreate(void *,double);
extern double CFDateGetAbsoluteTime(id);
extern double CFDateGetTimeIntervalSinceDate(id,id);
extern int CFDateCompare(id,id,void *);
extern id CFDateFormatterCreate(void *,id,int,int);
extern void CFDateFormatterSetFormat(id,id);
extern id CFDateFormatterGetFormat(id);
extern id CFDateFormatterCreateStringWithDate(void *,id,id);
extern id CFDateFormatterCreateStringWithAbsoluteTime(void *,id,double);
@interface NSCharacterSet : NSObject
+ (id)decimalDigitCharacterSet;
+ (id)alphanumericCharacterSet;
+ (id)characterSetWithCharactersInString:(id)text;
- (BOOL)characterIsMember:(unsigned short)c;
- (id)invertedSet;
@end
@interface NSMutableCharacterSet : NSCharacterSet
- (void)formUnionWithCharacterSet:(id)set;
- (void)formIntersectionWithCharacterSet:(id)set;
- (void)addCharactersInString:(id)text;
- (void)removeCharactersInString:(id)text;
- (void)invert;
@end
extern id CFTimeZoneCopySystem(void);
extern id CFTimeZoneCopyDefault(void);
extern id CFTimeZoneCreateWithTimeIntervalFromGMT(void *,double);
extern double CFTimeZoneGetSecondsFromGMT(id,double);
extern int CFAbsoluteTimeGetDayOfWeek(double,id);
@interface NSDate : NSObject
+ (id)dateWithTimeIntervalSince1970:(double)seconds;
- (double)timeIntervalSince1970;
- (id)dateByAddingTimeInterval:(double)seconds;
+ (id)dateWithTimeIntervalSinceReferenceDate:(double)seconds;
- (double)timeIntervalSinceReferenceDate;
- (double)timeIntervalSinceDate:(id)date;
+ (id)date;
+ (id)dateWithTimeIntervalSinceNow:(double)seconds;
@end
@interface NSDateFormatter : NSObject
- (void)setCalendar:(id)calendar;
- (id)calendar;
- (id)dateFromString:(id)text;
- (void)setDateStyle:(unsigned)style;
- (void)setTimeStyle:(unsigned)style;
- (unsigned)dateStyle;
- (unsigned)timeStyle;
- (void)setDateFormat:(id)format;
- (id)dateFormat;
- (void)setTimeZone:(id)zone;
- (id)timeZone;
- (id)stringFromDate:(id)date;
@end
static unsigned formatterZonesReleased;
// A fixed offset isolates ownership and formatting from the host's timezone.
@interface FormatterZone : NSObject @end
@implementation FormatterZone
- (int)secondsFromGMT { return -5400; }
- (id)abbreviation { return @"Fixture"; }
- (void)dealloc { formatterZonesReleased++; [super dealloc]; }
@end
extern unsigned long long mach_absolute_time(void);
extern double CACurrentMediaTime(void);
static unsigned calendar_smoke(void) {
    unsigned failures=0;
    // The interpreter exposes nanosecond Mach ticks, microsecond clock_t
    // ticks and media time in seconds on the same monotonic timeline.
    unsigned long long machBefore=mach_absolute_time();
    clock_t ticks=clock();
    double media=CACurrentMediaTime();
    unsigned long long machAfter=mach_absolute_time();
    failures += sizeof(ticks)!=4 || CLOCKS_PER_SEC!=1000000;
    // Compare in nanoseconds without requiring a 64-bit divide or a
    // 64-bit integer-to-double helper in this standalone ARMv6 fixture.
    unsigned long long clockNS=(unsigned long long)ticks*1000;
    unsigned long long mediaNS=(unsigned long long)(unsigned)(media*1.0e6)*1000;
    failures += clockNS+999<machBefore || clockNS>machAfter;
    failures += mediaNS+1000<machBefore || mediaNS>machAfter+1;
    id pool=[[NSAutoreleasePool alloc] init];
    id reference=[NSDate dateWithTimeIntervalSinceReferenceDate:0];
    failures += [[NSDate dateWithTimeIntervalSinceReferenceDate:3.25] timeIntervalSinceDate:reference]!=3.25;
    failures += [[NSDate dateWithTimeIntervalSinceReferenceDate:-7] timeIntervalSinceDate:0]!=-7;
    id system=CFTimeZoneCopySystem();
    failures += !system || ![system name] || system!=[NSTimeZone systemTimeZone];
    time_t stamp=978307200;
    struct tm utc,local;
    failures += !gmtime_r(&stamp,&utc) || !localtime_r(&stamp,&local);
    failures += utc.tm_hour!=0 || utc.tm_mday!=1 || utc.tm_gmtoff!=0;
    failures += local.tm_gmtoff!=[system secondsFromGMTForDate:reference];
    failures += local.tm_gmtoff!=CFTimeZoneGetSecondsFromGMT(system,0);
    failures += localtime(&stamp)->tm_hour!=local.tm_hour || !local.tm_zone;
    char offset[64];
    failures += strftime(offset,sizeof offset,"%z %Z",&local)<7;
    failures += mktime(&local)!=stamp;
    failures += gmtime(&stamp)->tm_hour!=0;
    id west=[NSTimeZone timeZoneWithName:@"GMT-03:30"];
    const char *zoneText=[[west description] UTF8String];
    failures += !zoneText || !strstr(zoneText,"GMT-03:30") || !strstr(zoneText,"-12600");
    failures += !west || [west secondsFromGMTForDate:reference]!=-12600;
    failures += [NSTimeZone timeZoneWithName:@"GMT+28:55"]!=0;
    id east=CFTimeZoneCreateWithTimeIntervalFromGMT(0,20700);
    failures += !east || [east secondsFromGMTForDate:reference]!=20700;
    [NSTimeZone setDefaultTimeZone:west];
    id copy=CFTimeZoneCopyDefault();
    failures += copy!=west || [NSTimeZone localTimeZone]!=west || [NSTimeZone systemTimeZone]!=system;
    failures += CFAbsoluteTimeGetDayOfWeek(0,west)!=7 || CFAbsoluteTimeGetDayOfWeek(0,0)!=1;
    id previous=CFDateCreate(0,-0.75);
    failures += !previous || CFGetTypeID(previous)!=CFDateGetTypeID();
    failures += [previous timeIntervalSinceReferenceDate]!=-0.75 || CFDateGetAbsoluteTime(reference)!=0;
    failures += CFDateGetTimeIntervalSinceDate(previous,reference)!=-0.75;
    failures += CFDateCompare(previous,reference,0)!=-1 || CFDateCompare(reference,reference,0)!=0;
    id cfFormatter=CFDateFormatterCreate(0,0,1,0);
    failures += !cfFormatter || CFGetTypeID(cfFormatter)!=CFDateFormatterGetTypeID();
    failures += ![CFDateFormatterGetFormat(cfFormatter) isEqualToString:@"M/d/yy"];
    id shortDate=CFDateFormatterCreateStringWithAbsoluteTime(0,cfFormatter,0);
    failures += ![shortDate isEqualToString:@"12/31/00"];
    CFDateFormatterSetFormat(cfFormatter,@"yyyy-MM-dd HH:mm:ss.SSS");
    id stampText=CFDateFormatterCreateStringWithDate(0,cfFormatter,previous);
    failures += ![stampText isEqualToString:@"2000-12-31 20:29:59.250"];
    CFRelease(stampText); CFRelease(shortDate); CFRelease(cfFormatter); CFRelease(previous);
    NSCharacterSet *digits=[NSCharacterSet decimalDigitCharacterSet];
    failures += ![digits characterIsMember:'0'] || ![digits characterIsMember:0x669];
    failures += ![digits characterIsMember:0xff15] || [digits characterIsMember:0xb2] || [digits characterIsMember:'a'];
    NSMutableCharacterSet *allowed=[digits mutableCopy];
    [allowed formUnionWithCharacterSet:[NSCharacterSet characterSetWithCharactersInString:@"+-A"]];
    NSCharacterSet *saved=[allowed copy];
    [allowed formIntersectionWithCharacterSet:[NSCharacterSet alphanumericCharacterSet]];
    failures += ![saved characterIsMember:'+'] || [allowed characterIsMember:'+'] || ![allowed characterIsMember:'A'];
    [allowed invert]; [allowed addCharactersInString:@"0"]; [allowed removeCharactersInString:@"+"];
    failures += ![allowed characterIsMember:'0'] || [allowed characterIsMember:'1'] || [allowed characterIsMember:'+'];
    [allowed formUnionWithCharacterSet:[digits invertedSet]];
    failures += ![allowed characterIsMember:'+'] || [allowed characterIsMember:'1'] || [digits characterIsMember:'A'];
    [allowed formIntersectionWithCharacterSet:allowed];
    failures += ![allowed characterIsMember:'0'];
    [saved release]; [allowed release];
    NSCalendar *calendar=[[NSCalendar alloc] initWithCalendarIdentifier:NSGregorianCalendar];
    failures += !calendar || ![[calendar calendarIdentifier] isEqualToString:NSGregorianCalendar];
    failures += [[NSCalendar currentCalendar] timeZone]!=west;
    NSDateComponents *parts=[calendar components:0x2fc fromDate:reference];
    failures += [parts year]!=2000 || [parts month]!=12 || [parts day]!=31 || [parts weekday]!=1;
    failures += [parts hour]!=20 || [parts minute]!=30;
    failures += [[calendar dateFromComponents:parts] timeIntervalSince1970]!=978307200;
    [calendar setTimeZone:east];
    parts=[calendar components:0x60 fromDate:reference];
    failures += [parts hour]!=5 || [parts minute]!=45 || [parts year]!=0x7fffffff;
    NSDateFormatter *formatter=[[NSDateFormatter alloc] init];
    [formatter setCalendar:calendar]; [calendar setTimeZone:west];
    failures += [[formatter calendar] timeZone]!=east;
    [formatter setDateFormat:@"yyyy-MM-dd HH:mm Z"];
    failures += ![[formatter stringFromDate:reference] isEqualToString:@"2001-01-01 05:45 +0545"];
    NSDate *decoded=[formatter dateFromString:@"2000-12-31 20:30 -0330"];
    failures += !decoded || [decoded timeIntervalSince1970]!=978307200;
    failures += [formatter dateFromString:@"2001-02-29 12:00 +0000"]!=0;
    [formatter setDateFormat:@"yyyyMMddHHmmss"];
    decoded=[formatter dateFromString:@"20010101054500"];
    failures += !decoded || [decoded timeIntervalSince1970]!=978307200;
    [formatter setDateFormat:@"yyyy-MM-dd HH:mm Z"];
    [formatter setCalendar:0];
    failures += ![[formatter stringFromDate:reference] isEqualToString:@"2000-12-31 20:30 -0330"];
    parts=[[NSDateComponents alloc] init];
    [parts setYear:2000]; [parts setMonth:1]; [parts setDay:31];
    id start=[calendar dateFromComponents:parts];
    NSDateComponents *delta=[[NSDateComponents alloc] init];
    [delta setMonth:1];
    id leap=[calendar dateByAddingComponents:delta toDate:start options:0];
    failures += ![[formatter stringFromDate:leap] isEqualToString:@"2000-02-29 00:00 -0330"];
    failures += [[NSDate dateWithTimeIntervalSince1970:-0.5] timeIntervalSince1970]!=-0.5;
    failures += [[reference dateByAddingTimeInterval:-0.25] timeIntervalSinceReferenceDate]!=-0.25;
    [NSTimeZone setDefaultTimeZone:0];
    failures += [NSTimeZone defaultTimeZone]!=system;
    [delta release]; [parts release]; [formatter release]; [calendar release];
    CFRelease(copy); CFRelease(east); CFRelease(system); [pool release];
    printf("S5LBOX-HLE-CALENDAR %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned date_formatter_smoke(void) {
    [NSTimeZone setDefaultTimeZone:[NSTimeZone timeZoneForSecondsFromGMT:0]];
    unsigned failures=0;
    NSDateFormatter *f=[[NSDateFormatter alloc] init];
    id date=[NSDate dateWithTimeIntervalSinceReferenceDate:0];
    failures += [f dateStyle]!=0 || [f timeStyle]!=0 || ![[f stringFromDate:date] isEqualToString:@""];
    failures += [f stringFromDate:0]!=0;
    id dates[]={@"",@"1/1/01",@"Jan 1, 2001",@"January 1, 2001",@"Monday, January 1, 2001"};
    id times[]={@"",@"12:00 AM",@"12:00:00 AM",@"12:00:00 AM GMT",@"12:00:00 AM Greenwich Mean Time"};
    for(unsigned i=0;i<5;i++) {
        [f setTimeStyle:0]; [f setDateStyle:i];
        failures += [f dateStyle]!=i || ![[f stringFromDate:date] isEqualToString:dates[i]];
        [f setDateStyle:0]; [f setTimeStyle:i];
        failures += [f timeStyle]!=i || ![[f stringFromDate:date] isEqualToString:times[i]];
    }
    [f setDateStyle:1]; [f setTimeStyle:1];
    failures += ![[f stringFromDate:date] isEqualToString:@"1/1/01, 12:00 AM"];
    [f setDateStyle:2];
    failures += ![[f stringFromDate:date] isEqualToString:@"Jan 1, 2001 at 12:00 AM"];
    NSMutableString *format=[@"yyyy-MM-dd 'at' HH:mm:ss.SSSSSS Z" mutableCopy];
    [f setDateFormat:format];
    [format setString:@"'changed'"]; [format release];
    failures += ![[f dateFormat] isEqualToString:@"yyyy-MM-dd 'at' HH:mm:ss.SSSSSS Z"];
    struct { double reference; id text; } fixed[]={
        {0.125,@"2001-01-01 at 00:00:00.125000 +0000"},
        {-0.125,@"2000-12-31 at 23:59:59.875000 +0000"},
        {-978307200.25,@"1969-12-31 at 23:59:59.750000 +0000"},
        {0.9996,@"2001-01-01 at 00:00:01.000000 +0000"},
        {-0.0004,@"2001-01-01 at 00:00:00.000000 +0000"},
        {1169176448.0,@"2038-01-19 at 03:14:08.000000 +0000"},
        {3129235200.0,@"2100-03-01 at 00:00:00.000000 +0000"}
    };
    for(unsigned i=0;i<sizeof(fixed)/sizeof(*fixed);i++)
        failures += ![[f stringFromDate:[NSDate dateWithTimeIntervalSinceReferenceDate:fixed[i].reference]] isEqualToString:fixed[i].text];
    [f setDateFormat:@"EEE EEEE M MM MMM MMMM MMMMM LLLL h hh H HH a 'o''clock' ''"];
    failures += ![[f stringFromDate:date] isEqualToString:@"Mon Monday 1 01 Jan January J January 12 12 0 00 AM o'clock '"];
    [f setDateFormat:@"h:mm a"];
    failures += ![[f stringFromDate:[NSDate dateWithTimeIntervalSinceReferenceDate:46800]] isEqualToString:@"1:00 PM"];
    // Changing either style discards a custom format; nil restores the styles.
    [f setTimeStyle:1]; [f setDateStyle:1];
    failures += ![[f stringFromDate:date] isEqualToString:@"1/1/01, 12:00 AM"];
    [f setDateFormat:@"'literal'"]; [f setDateFormat:0];
    failures += ![[f stringFromDate:date] isEqualToString:@"1/1/01, 12:00 AM"];
    FormatterZone *zone=[[FormatterZone alloc] init];
    [f setTimeZone:zone]; [f setTimeZone:zone]; [zone release];
    failures += formatterZonesReleased!=0 || [f timeZone]!=zone;
    [f setDateFormat:@"yyyy-MM-dd HH:mm Z z"];
    failures += ![[f stringFromDate:date] isEqualToString:@"2000-12-31 22:30 -0130 Fixture"];
    [f setTimeZone:0];
    failures += formatterZonesReleased!=1 || ![f timeZone];
    failures += ![[f stringFromDate:date] isEqualToString:@"2001-01-01 00:00 +0000 GMT"];
    zone=[[FormatterZone alloc] init]; [f setTimeZone:zone]; [zone release];
    [f release]; failures += formatterZonesReleased!=2;
    [NSTimeZone setDefaultTimeZone:0];
    printf("S5LBOX-HLE-DATE-FORMATTER %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface NSScanner : NSObject
+ (id)scannerWithString:(id)string;
- (BOOL)scanHexInt:(unsigned *)value;
- (BOOL)scanHexLongLong:(unsigned long long *)value;
- (BOOL)scanFloat:(float *)value;
- (BOOL)scanDouble:(double *)value;
- (BOOL)scanUpToString:(id)stop intoString:(id *)value;
- (BOOL)scanString:(id)string intoString:(id *)value;
- (void)setCharactersToBeSkipped:(id)set;
- (unsigned)scanLocation;
- (void)setScanLocation:(unsigned)position;
@end
@interface NSRunLoop : NSObject
+ (id)currentRunLoop;
- (void)runUntilDate:(id)date;
- (BOOL)runMode:(id)mode beforeDate:(id)date;
- (void)cancelPerformSelectorsWithTarget:(id)target;
- (void)cancelPerformSelector:(SEL)selector target:(id)target argument:(id)argument;
@end
extern id kCFPreferencesCurrentApplication;
extern BOOL CFPreferencesGetAppBooleanValue(id,id,unsigned char *);
extern int CFPreferencesGetAppIntegerValue(id,id,unsigned char *);
extern void CFPreferencesSetAppValue(id,id,id);
extern id CFPreferencesCopyAppValue(id,id);
extern BOOL CFPreferencesAppSynchronize(id);
@interface NSThread : NSObject
+ (id)currentThread;
+ (id)mainThread;
+ (BOOL)isMainThread;
+ (void)exit;
+ (void)sleepForTimeInterval:(double)seconds;
- (id)initWithTarget:(id)target selector:(SEL)selector object:(id)object;
- (void)start;
- (void)cancel;
- (BOOL)isCancelled;
- (BOOL)isFinished;
- (BOOL)isExecuting;
- (BOOL)isMainThread;
@end
extern _Bool OSSpinLockTry(volatile int *);
extern void OSSpinLockLock(volatile int *);
extern void OSSpinLockUnlock(volatile int *);
extern int OSAtomicAdd32(int,volatile int *);
extern int OSAtomicOr32Barrier(unsigned,volatile unsigned *);
extern _Bool OSAtomicTestAndSet(unsigned,volatile void *);
extern _Bool OSAtomicTestAndClearBarrier(unsigned,volatile void *);
extern int OSAtomicAnd32(unsigned,volatile unsigned *);
extern int OSAtomicXor32Barrier(unsigned,volatile unsigned *);
@interface SpinProbe : NSObject {
@public volatile int lock,ready,entered;
}
- (void)worker:(id)unused;
@end
@implementation SpinProbe
- (void)worker:(id)unused {
    (void)unused;
    ready=1;
    OSSpinLockLock(&lock);
    entered=1;
    OSSpinLockUnlock(&lock);
}
@end
extern int sched_get_priority_min(int);
extern int sched_get_priority_max(int);
extern void *sbrk(int);
extern int *__error(void);
static unsigned process_api_smoke(void) {
    unsigned failures=0;
    for(int policy=1;policy<=4;policy++) {
        failures += sched_get_priority_min(policy)!=15;
        failures += sched_get_priority_max(policy)!=47;
    }
    unsigned char *base=sbrk(0);
    if (base==(void *)-1 || !base) return failures+1;
    failures += sbrk(33)!=base;
    if (sbrk(0)!=base+33) return failures+1;
    failures += base[0]!=0 || base[32]!=0;
    base[32]=0xa5;
    failures += sbrk(-1)!=base+33;
    failures += sbrk(4*1024*1024)!=(void *)-1 || *__error()!=12;
    failures += sbrk(17)!=base+33 || sbrk(0)!=base+50 || base[32]!=0xa5;
    return failures;
}
static unsigned spinlock_smoke(void) {
    unsigned failures=process_api_smoke();
    SpinProbe *p=[[SpinProbe alloc] init];
    failures+=!OSSpinLockTry(&p->lock) || OSSpinLockTry(&p->lock);
    NSThread *worker=[[NSThread alloc] initWithTarget:p selector:@selector(worker:) object:0];
    [worker start];
    for (unsigned i=0;i<1000 && !p->ready;i++) [NSThread sleepForTimeInterval:0.001];
    failures+=!p->ready || p->entered;
    OSSpinLockUnlock(&p->lock);
    for (unsigned i=0;i<1000 && ![worker isFinished];i++) [NSThread sleepForTimeInterval:0.001];
    failures+=![worker isFinished] || !p->entered || p->lock;
    volatile unsigned char bitset[]={0,1,0};
    failures += OSAtomicTestAndSet(8,bitset) || bitset[1]!=0x81;
    failures += !OSAtomicTestAndSet(8,bitset);
    failures += !OSAtomicTestAndClearBarrier(15,bitset) || bitset[1]!=0x80;
    failures += OSAtomicTestAndClearBarrier(15,bitset) || bitset[0]!=0 || bitset[2]!=0;
    volatile unsigned bits=0x12;
    failures += (unsigned)OSAtomicOr32Barrier(0x80000021,&bits)!=0x80000033u || bits!=0x80000033u;
    failures += OSAtomicAnd32(0x73,&bits)!=0x33 || bits!=0x33;
    failures += OSAtomicXor32Barrier(0x63,&bits)!=0x50 || bits!=0x50;
    volatile int value=0x7fffffff;
    failures+=OSAtomicAdd32(1,&value)!=(-2147483647-1);
    [worker release]; [p release];
    return failures;
}
@interface NSCondition : NSObject
- (void)setName:(id)name;
- (id)name;
- (void)lock;
- (void)unlock;
- (void)wait;
- (BOOL)waitUntilDate:(id)limit;
- (void)signal;
- (void)broadcast;
@end
@interface ConditionProbe : NSObject {
@public NSCondition *gate; unsigned entered, permits, finished;
}
- (void)worker:(id)unused;
@end
@implementation ConditionProbe
- (void)worker:(id)unused {
    (void)unused;
    [gate lock];
    entered++;
    while (!permits) [gate wait];
    permits--; finished++;
    [gate unlock];
}
@end
static unsigned condition_smoke(void) {
    unsigned failures=0;
    ConditionProbe *probe=[[ConditionProbe alloc] init];
    NSCondition *gate=probe->gate=[[NSCondition alloc] init];
    NSMutableString *name=[@"door" mutableCopy];
    [gate setName:name]; [name setString:@"changed"]; [name release];
    failures += ![[gate name] isEqualToString:@"door"];
    [gate lock];
    [gate signal]; // Signals are not sticky.
    failures += [gate waitUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.003]];
    [gate unlock];
    NSThread *workers[2];
    for (unsigned i=0;i<2;i++) {
        workers[i]=[[NSThread alloc] initWithTarget:probe selector:@selector(worker:) object:0];
        [workers[i] start];
    }
    for (unsigned i=0;i<1000;i++) {
        [gate lock]; unsigned ready=probe->entered; [gate unlock];
        if (ready==2) break;
        [NSThread sleepForTimeInterval:0.001];
    }
    [gate lock];
    failures += probe->entered!=2 || probe->finished!=0;
    probe->permits=1;
    [gate signal];
    [gate unlock];
    for (unsigned i=0;i<1000;i++) {
        [gate lock]; unsigned count=probe->finished; [gate unlock];
        if (count) break;
        [NSThread sleepForTimeInterval:0.001];
    }
    [gate lock];
    failures += probe->finished!=1;
    probe->permits=2;
    [gate broadcast];
    [gate unlock];
    for (unsigned j=0;j<2;j++) {
        for (unsigned i=0;i<1000 && ![workers[j] isFinished];i++) [NSThread sleepForTimeInterval:0.001];
        failures += ![workers[j] isFinished];
        [workers[j] release];
    }
    [gate lock]; failures += probe->finished!=2; [gate unlock];
    [gate release]; [probe release];
    printf("S5LBOX-HLE-CONDITIONS %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static id observedMainThread,observedWorkerThread;
static volatile unsigned threadIdentityFailures;
@interface ThreadIdentityProbe : NSObject
- (void)worker:(id)sender;
@end
@implementation ThreadIdentityProbe
- (void)worker:(id)sender {
    (void)sender;
    observedMainThread=[NSThread mainThread];
    observedWorkerThread=[NSThread currentThread];
    threadIdentityFailures += !observedMainThread || observedMainThread==observedWorkerThread;
    threadIdentityFailures += [NSThread isMainThread] || [observedWorkerThread isMainThread];
    threadIdentityFailures += ![observedMainThread isMainThread] || ![observedMainThread isExecuting];
    threadIdentityFailures += observedMainThread!=[NSThread mainThread] || observedWorkerThread!=[NSThread currentThread];
}
@end
static unsigned dispatchClassCalls;
@interface DispatchProbe : NSObject {
@public NSThread *expected; NSMutableString *order; unsigned calls,failures,ready,stop;
}
+ (void)recordClass:(id)value;
- (void)record:(id)value;
- (void)recordWithoutArgument;
- (void)worker:(id)sender;
- (void)sendToMain:(id)target;
@end
@implementation DispatchProbe
+ (void)recordClass:(id)value {
    if ([NSThread isMainThread] && [value isEqualToString:@"class"]) dispatchClassCalls++;
}
- (void)record:(id)value {
    failures += [NSThread currentThread]!=expected;
    [order appendString:value]; calls++;
}
- (void)recordWithoutArgument { [self record:@"N"]; }
- (void)worker:(id)sender {
    (void)sender;
    id pool=[[NSAutoreleasePool alloc] init];
    expected=[NSThread currentThread]; ready=1;
    for (unsigned i=0;i<1000 && !stop;i++)
        [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.002]];
    [pool release];
}
- (void)sendToMain:(id)target {
    [target performSelector:@selector(record:) onThread:[NSThread mainThread] withObject:@"D" waitUntilDone:1];
}
@end
static volatile unsigned exitTargetReleased, exitWorkerReached;
@interface ExitTarget : NSObject
- (void)worker:(id)sender;
@end
@implementation ExitTarget
- (void)worker:(id)sender {
    (void)sender;
    [NSThread sleepForTimeInterval:0.001];
    exitWorkerReached++;
    [NSThread exit];
    exitWorkerReached+=100;
}
- (void)dealloc { exitTargetReleased++; [super dealloc]; }
@end
typedef unsigned CFTypeID;
extern CFTypeID CFGetTypeID(id object);
#define CF_TYPE(name) extern CFTypeID CF##name##GetTypeID(void)
CF_TYPE(String); CF_TYPE(Number); CF_TYPE(Boolean); CF_TYPE(Array);
CF_TYPE(Dictionary); CF_TYPE(Data); CF_TYPE(Date); CF_TYPE(URL);
CF_TYPE(Set); CF_TYPE(Null); CF_TYPE(CharacterSet); CF_TYPE(Locale);
CF_TYPE(TimeZone); CF_TYPE(RunLoop); CF_TYPE(RunLoopTimer); CF_TYPE(Bundle);
CF_TYPE(UUID); CF_TYPE(Error);
#undef CF_TYPE
extern id const kCFBooleanTrue,kCFBooleanFalse;
extern id CFUUIDCreate(void *allocator);
extern id CFBundleCreate(void *,id);
@interface NSBundle : NSObject
+ (id)bundleWithURL:(id)url;
- (id)pathsForResourcesOfType:(id)extension inDirectory:(id)subdirectory;
+ (id)mainBundle;
+ (id)allBundles;
+ (id)bundleWithPath:(id)path;
+ (id)bundleForClass:(Class)class;
- (id)bundlePath;
- (id)bundleIdentifier;
- (id)executablePath;
- (id)pathForResource:(id)name ofType:(id)type;
- (id)localizedStringForKey:(id)key value:(id)value table:(id)table;
@end
@interface NSIndexPath : NSObject
+ (id)indexPathForRow:(int)row inSection:(int)section;
- (unsigned)length;
- (unsigned)indexAtPosition:(unsigned)position;
- (int)row;
- (int)section;
- (id)indexPathByAddingIndex:(unsigned)index;
- (id)indexPathByRemovingLastIndex;
- (BOOL)isEqual:(id)other;
- (int)compare:(id)other;
@end
@interface NSURL : NSObject
- (BOOL)isFileURL;
- (id)path;
- (id)host;
- (id)port;
- (id)scheme;
- (id)query;
- (id)fragment;
- (id)absoluteString;
+ (id)fileURLWithPath:(id)path;
+ (id)URLWithString:(id)string;
@end
@interface NSData : NSObject
+ (id)dataWithBytes:(const void *)bytes length:(unsigned)length;
+ (id)dataWithContentsOfURL:(id)url options:(unsigned)options error:(id *)error;
+ (id)dataWithContentsOfFile:(id)path options:(unsigned)options error:(id *)error;
- (BOOL)writeToURL:(id)url atomically:(BOOL)atomic;
- (BOOL)writeToURL:(id)url options:(unsigned)options error:(id *)error;
- (BOOL)writeToFile:(id)path options:(unsigned)options error:(id *)error;
- (unsigned)length;
- (const void *)bytes;
@end
@interface NSMutableData : NSData
- (void)appendBytes:(const void *)bytes length:(unsigned)length;
@end
@interface NSError : NSObject
+ (id)errorWithDomain:(id)domain code:(int)code userInfo:(id)info;
- (int)code;
- (id)description;
- (id)localizedDescription;
- (id)domain;
- (id)userInfo;
@end
extern id const NSLocalizedDescriptionKey, NSLocalizedFailureReasonErrorKey;
@interface NSFileManager : NSObject
+ (id)defaultManager;
- (BOOL)createDirectoryAtPath:(id)path withIntermediateDirectories:(BOOL)intermediates attributes:(id)attributes error:(id *)error;
- (BOOL)createFileAtPath:(id)path contents:(id)contents attributes:(id)attributes;
- (BOOL)setAttributes:(id)attributes ofItemAtPath:(id)path error:(id *)error;
- (id)attributesOfItemAtPath:(id)path error:(id *)error;
- (BOOL)removeItemAtPath:(id)path error:(id *)error;
- (BOOL)fileExistsAtPath:(id)path;
@end
static unsigned ordinaryManagerDeallocations;
@interface FileManagerProbe : NSFileManager @end
@implementation FileManagerProbe
- (void)dealloc { ordinaryManagerDeallocations++; [super dealloc]; }
@end
extern id NSTemporaryDirectory(void);
extern id const NSFilePosixPermissions;
extern id const NSFileOwnerAccountName,NSFileOwnerAccountID,NSFileGroupOwnerAccountName,NSFileGroupOwnerAccountID;
extern int chmod(const char *, unsigned short);
static unsigned permissions_smoke(BOOL unavailable) {
    unsigned failures=0;
    NSFileManager *fm=[NSFileManager defaultManager];
    id base=[NSTemporaryDirectory() stringByAppendingPathComponent:@"permissions-fixture"];
    id child=[base stringByAppendingPathComponent:@"child"];
    id leaf=[child stringByAppendingPathComponent:@"save"];
    id blocked=[leaf stringByAppendingPathComponent:@"blocked"];
    id later=[base stringByAppendingPathComponent:@"later"];
    [fm removeItemAtPath:leaf error:0]; [fm removeItemAtPath:child error:0];
    [fm removeItemAtPath:later error:0]; [fm removeItemAtPath:base error:0];
    failures += chmod([child UTF8String],0700)!=-1 || *__error()!=2;
    failures += chmod("",0700)!=-1 || *__error()!=2;
    failures += chmod([child UTF8String],04777)!=-1 || *__error()!=22;
    id mode750=[NSDictionary dictionaryWithObject:[NSNumber numberWithInt:0750] forKey:NSFilePosixPermissions];
    id error=0;
    BOOL created=[fm createDirectoryAtPath:child withIntermediateDirectories:1 attributes:mode750 error:&error];
    if (unavailable) {
        failures += created || [fm fileExistsAtPath:base] || error==0;
        return failures;
    }
    failures += !created || error!=0;
    id attrs=[fm attributesOfItemAtPath:base error:&error];
    failures += ![[attrs objectForKey:NSFileOwnerAccountName] isEqualToString:@"mobile"];
    failures += ![[attrs objectForKey:NSFileGroupOwnerAccountName] isEqualToString:@"mobile"];
    failures += [[attrs objectForKey:NSFileOwnerAccountID] unsignedLongValue]!=501;
    failures += [[attrs objectForKey:NSFileGroupOwnerAccountID] unsignedLongValue]!=501;
    failures += [[attrs objectForKey:NSFilePosixPermissions] unsignedLongValue]!=0750 || error!=0;
    attrs=[fm attributesOfItemAtPath:child error:&error];
    failures += [[attrs objectForKey:NSFilePosixPermissions] unsignedLongValue]!=0750;
    failures += chmod([child UTF8String],0740)!=0;
    attrs=[fm attributesOfItemAtPath:child error:&error];
    failures += [[attrs objectForKey:NSFilePosixPermissions] unsignedLongValue]!=0740;
    id mode700=[NSDictionary dictionaryWithObject:[NSNumber numberWithInt:0700] forKey:NSFilePosixPermissions];
    failures += ![fm setAttributes:mode700 ofItemAtPath:child error:&error] || error!=0;
    attrs=[fm attributesOfItemAtPath:child error:&error];
    failures += [[attrs objectForKey:NSFilePosixPermissions] unsignedLongValue]!=0700;
    failures += ![fm createDirectoryAtPath:later withIntermediateDirectories:1 attributes:mode700 error:&error];
    attrs=[fm attributesOfItemAtPath:base error:&error];
    failures += [[attrs objectForKey:NSFilePosixPermissions] unsignedLongValue]!=0750;
    id mode640=[NSDictionary dictionaryWithObject:[NSNumber numberWithInt:0640] forKey:NSFilePosixPermissions];
    failures += ![fm createFileAtPath:leaf contents:0 attributes:mode640];
    attrs=[fm attributesOfItemAtPath:leaf error:&error];
    failures += [[attrs objectForKey:NSFilePosixPermissions] unsignedLongValue]!=0640;
    error=0;
    failures += [fm createDirectoryAtPath:blocked withIntermediateDirectories:1 attributes:0 error:&error] || error==0;
    error=0;
    id invalid=[NSDictionary dictionaryWithObject:[NSNumber numberWithInt:04755] forKey:NSFilePosixPermissions];
    failures += [fm setAttributes:invalid ofItemAtPath:leaf error:&error] || error==0;
    attrs=[fm attributesOfItemAtPath:leaf error:0];
    failures += [[attrs objectForKey:NSFilePosixPermissions] unsignedLongValue]!=0640;
    error=0;
    failures += [fm attributesOfItemAtPath:@"/missing-permissions-fixture" error:&error]!=0;
    failures += [(NSError *)error code]!=260;
    [fm removeItemAtPath:leaf error:0]; [fm removeItemAtPath:child error:0];
    [fm removeItemAtPath:later error:0]; [fm removeItemAtPath:base error:0];
    failures += [fm fileExistsAtPath:base];
    return failures;
}
@interface NSUserDefaults : NSObject
- (BOOL)synchronize;
- (id)objectForKey:(id)key;
- (void)setObject:(id)object forKey:(id)key;
- (void)removeObjectForKey:(id)key;
+ (id)standardUserDefaults;
- (int)integerForKey:(id)key;
- (void)setInteger:(int)value forKey:(id)key;
@end
@interface UIColor : NSObject
+ (id)colorWithHue:(float)h saturation:(float)s brightness:(float)b alpha:(float)a;
+ (id)colorWithPatternImage:(id)image;
- (id)colorWithAlphaComponent:(float)alpha;
- (void)setFill;
- (void)setStroke;
- (void)set;
+ (id)colorWithRed:(float)red green:(float)green blue:(float)blue alpha:(float)alpha;
+ (id)whiteColor;
- (id)CGColor;
@end
@interface UIView : NSObject
+ (BOOL)areAnimationsEnabled;
+ (void)setAnimationsEnabled:(BOOL)enabled;
+ (void)beginAnimations:(id)name context:(void *)context;
+ (void)setAnimationBeginsFromCurrentState:(BOOL)enabled;
+ (void)setAnimationTransition:(int)transition forView:(id)view cache:(BOOL)cache;
+ (void)commitAnimations;
- (void)setBounds:(CGRect)bounds;
- (void)setClipsToBounds:(BOOL)clips;
- (BOOL)clipsToBounds;
- (id)initWithFrame:(CGRect)rect;
- (void)setFrame:(CGRect)rect;
- (CGRect)frame;
- (CGRect)bounds;
- (void)layoutSubviews;
- (void)setNeedsLayout;
- (void)layoutIfNeeded;
- (unsigned)autoresizingMask;
- (void)setAutoresizingMask:(unsigned)mask;
- (BOOL)autoresizesSubviews;
- (void)setAutoresizesSubviews:(BOOL)enabled;
- (void)setBackgroundColor:(id)color;
- (id)backgroundColor;
- (void)addSubview:(id)view;
- (BOOL)isHidden;
- (void)insertSubview:(id)view aboveSubview:(id)sibling;
- (void)exchangeSubviewAtIndex:(int)i withSubviewAtIndex:(int)j;
- (void)insertSubview:(id)view belowSubview:(id)sibling;
- (id)subviews;
- (id)superview;
- (void)removeFromSuperview;
- (BOOL)becomeFirstResponder;
- (BOOL)resignFirstResponder;
- (id)layer;
- (void)setNeedsDisplay;
- (void)setNeedsDisplayInRect:(CGRect)rect;
- (BOOL)isUserInteractionEnabled;
- (void)setUserInteractionEnabled:(BOOL)enabled;
- (id)hitTest:(CGPoint)point withEvent:(id)event;
- (void)touchesBegan:(id)touches withEvent:(id)event;
@end
@interface UIScrollView : UIView
- (BOOL)isScrollEnabled;
- (void)setScrollEnabled:(BOOL)value;
- (BOOL)isTracking;
- (BOOL)isDragging;
- (BOOL)isDecelerating;
- (BOOL)bounces;
- (void)setBounces:(BOOL)value;
- (BOOL)alwaysBounceVertical;
- (void)setAlwaysBounceVertical:(BOOL)value;
- (BOOL)alwaysBounceHorizontal;
- (void)setAlwaysBounceHorizontal:(BOOL)value;
- (void)touchesMoved:(id)touches withEvent:(id)event;
- (void)touchesEnded:(id)touches withEvent:(id)event;
- (void)touchesCancelled:(id)touches withEvent:(id)event;
- (void)setDelegate:(id)delegate;
- (void)setContentInset:(UIEdgeInsets)inset;
- (UIEdgeInsets)contentInset;
- (void)setScrollIndicatorInsets:(UIEdgeInsets)inset;
- (UIEdgeInsets)scrollIndicatorInsets;
- (void)setContentSize:(CGSize)size;
- (void)setContentOffset:(CGPoint)offset animated:(BOOL)animated;
- (void)scrollRectToVisible:(CGRect)rect animated:(BOOL)animated;
- (CGSize)contentSize;
- (CGPoint)contentOffset;
- (void)setContentOffset:(CGPoint)offset;
@end
@interface CALayer : NSObject
- (void)setTransform:(Transform3D)value;
- (Transform3D)transform;
- (CGRect)contentsCenter;
- (void)setContentsCenter:(CGRect)rect;
- (CGRect)contentsRect;
- (void)setContentsRect:(CGRect)rect;
- (id)fillMode;
- (void)setFillMode:(id)value;
- (BOOL)masksToBounds;
- (void)setMasksToBounds:(BOOL)mask;
- (void)setFrame:(CGRect)frame;
- (void)setContentsScale:(float)scale;
- (float)contentsScale;
- (id)contents;
- (id)sublayers;
- (id)superlayer;
- (void)addSublayer:(id)layer;
- (void)insertSublayer:(id)layer above:(id)sibling;
- (void)insertSublayer:(id)layer below:(id)sibling;
- (void)displayIfNeeded;
- (BOOL)needsDisplay;
- (void)setNeedsDisplayInRect:(CGRect)rect;
- (void)addAnimation:(id)animation forKey:(id)key;
- (void)removeAnimationForKey:(id)key;
- (void)removeAllAnimations;
- (id)animationForKey:(id)key;
@end
extern id const kCATransition,kCATransitionFromRight,kCATransitionFromLeft,kCATransitionFromTop,kCATransitionFromBottom;
@interface CATransition : NSObject
+ (id)animation;
- (void)setType:(id)type;
- (id)type;
- (void)setSubtype:(id)subtype;
- (id)subtype;
- (void)setStartProgress:(float)value;
- (float)startProgress;
- (void)setEndProgress:(float)value;
- (float)endProgress;
- (void)setDuration:(double)duration;
- (double)duration;
- (void)setDelegate:(id)delegate;
- (id)delegate;
- (void)setRemovedOnCompletion:(BOOL)value;
@end
@interface CABasicAnimation : NSObject
+ (id)animationWithKeyPath:(id)path;
- (id)keyPath;
- (void)setFromValue:(id)value;
- (id)fromValue;
- (void)setToValue:(id)value;
- (id)toValue;
- (void)setByValue:(id)value;
- (id)byValue;
@end
extern id const kCAAnimationLinear,kCAAnimationDiscrete;
@interface CAKeyframeAnimation : NSObject
+ (id)animationWithKeyPath:(id)path;
- (id)keyPath;
- (void)setKeyTimes:(id)times;
- (id)keyTimes;
- (void)setValues:(id)values;
- (id)values;
- (void)setTimingFunctions:(id)funcs;
- (id)timingFunctions;
- (void)setCalculationMode:(id)mode;
- (id)calculationMode;
- (void)setDuration:(double)duration;
@end
@interface RedrawView : UIView { @public unsigned draws; CGRect drawn; }
@end
@implementation RedrawView
- (void)drawRect:(CGRect)rect { draws++; drawn=rect; }
@end
@interface CATransaction : NSObject
+ (void)begin;
+ (void)commit;
+ (void)flush;
+ (double)animationDuration;
+ (void)setAnimationDuration:(double)value;
+ (BOOL)disableActions;
+ (void)setDisableActions:(BOOL)value;
+ (id)animationTimingFunction;
+ (void)setAnimationTimingFunction:(id)value;
+ (id)valueForKey:(id)key;
+ (void)setValue:(id)value forKey:(id)key;
@end
@interface CAMediaTimingFunction : NSObject
+ (id)functionWithControlPoints:(float)x1 :(float)y1 :(float)x2 :(float)y2;
@end
@interface NSArray : NSObject
- (void)makeObjectsPerformSelector:(SEL)selector;
- (void)makeObjectsPerformSelector:(SEL)selector withObject:(id)argument;
+ (id)array;
+ (id)arrayWithObject:(id)object;
+ (id)arrayWithObjects:(const id *)objects count:(unsigned)count;
+ (id)arrayWithObjects:(id)first,...;
- (unsigned)count;
- (BOOL)containsObject:(id)object;
- (id)objectAtIndex:(unsigned)index;
- (id)sortedArrayUsingDescriptors:(id)descriptors;
- (id)sortedArrayUsingSelector:(SEL)selector;
@end
@interface NSKeyedArchiver : NSObject
+ (id)archivedDataWithRootObject:(id)object;
- (id)initForWritingWithMutableData:(id)data;
- (BOOL)allowsKeyedCoding;
- (void)encodeObject:(id)object;
- (void)encodeObject:(id)object forKey:(id)key;
- (void)encodeBool:(BOOL)value forKey:(id)key;
- (void)encodeFloat:(float)value forKey:(id)key;
- (void)encodeDouble:(double)value forKey:(id)key;
- (void)encodeInteger:(int)value forKey:(id)key;
- (void)encodeInt32:(int)value forKey:(id)key;
- (void)encodeInt64:(long long)value forKey:(id)key;
- (void)finishEncoding;
- (id)encodedData;
@end
@interface NSKeyedUnarchiver : NSObject
+ (void)setClass:(Class)value forClassName:(id)name;
+ (Class)classForClassName:(id)name;
- (void)setClass:(Class)value forClassName:(id)name;
- (Class)classForClassName:(id)name;
+ (id)unarchiveObjectWithData:(id)data;
- (id)initForReadingWithData:(id)data;
- (BOOL)allowsKeyedCoding;
- (id)decodeObject;
- (id)decodeObjectForKey:(id)key;
- (BOOL)decodeBoolForKey:(id)key;
- (float)decodeFloatForKey:(id)key;
- (double)decodeDoubleForKey:(id)key;
- (int)decodeIntegerForKey:(id)key;
- (int)decodeInt32ForKey:(id)key;
- (long long)decodeInt64ForKey:(id)key;
- (void)finishDecoding;
- (void)setDelegate:(id)delegate;
@end
@interface ArchiveFinishProbe : NSObject { @public unsigned phase,failures; BOOL clearDelegate; }
@end
@implementation ArchiveFinishProbe
- (void)unarchiverWillFinish:(NSKeyedUnarchiver *)reader {
    failures += phase!=0; phase=1;
    if(clearDelegate) [reader setDelegate:0];
}
- (void)unarchiverDidFinish:(NSKeyedUnarchiver *)reader {
    (void)reader; failures += phase!=1; phase=2;
}
@end
static unsigned archiveNodesReleased;
@interface ArchiveNode : NSObject { @public id first,second,keyed,selfReference; }
@end
@implementation ArchiveNode
- (void)encodeWithCoder:(NSKeyedArchiver *)coder {
    [coder encodeObject:first];
    [coder encodeObject:keyed forKey:@"$0"];
    [coder encodeObject:second];
    [coder encodeObject:selfReference forKey:@"self"];
}
- (id)initWithCoder:(NSKeyedUnarchiver *)coder {
    first=[[coder decodeObject] retain];
    keyed=[[coder decodeObjectForKey:@"$0"] retain];
    second=[[coder decodeObject] retain];
    selfReference=[coder decodeObjectForKey:@"self"]; // non-owning back reference
    return self;
}
- (void)dealloc {
    archiveNodesReleased++;
    [first release]; [second release]; [keyed release];
    [super dealloc];
}
@end
@interface ArchiveSubstitute : ArchiveNode @end
@implementation ArchiveSubstitute @end
static unsigned archive_smoke(void) {
    unsigned failures=0;
    NSAutoreleasePool *pool=[[NSAutoreleasePool alloc] init];
    NSMutableString *name=[@"caf\u00e9" mutableCopy];
    NSArray *strings=[NSArray arrayWithObjects:name,@"caf\u00e9",name,
        [NSMutableString stringWithString:@""],0];
    id stringData=[NSKeyedArchiver archivedDataWithRootObject:strings];
    [name appendString:@" changed"];
    NSArray *copies=[NSKeyedUnarchiver unarchiveObjectWithData:stringData];
    NSMutableString *copied=[copies objectAtIndex:0];
    failures += !copied || copied==name || copied!=[copies objectAtIndex:2];
    failures += ![copied isEqualToString:@"caf\u00e9"];
    [copied appendString:@"!"];
    failures += ![[copies objectAtIndex:2] isEqualToString:@"caf\u00e9!"];
    failures += ![[copies objectAtIndex:1] isEqualToString:@"caf\u00e9"];
    [[copies objectAtIndex:3] appendString:@"start"];
    failures += ![[copies objectAtIndex:3] isEqualToString:@"start"];
    [name release];
    ArchiveNode *child=[[ArchiveNode alloc] init];
    child->first=[@"nested-first" retain]; child->second=[@"nested-last" retain];
    child->keyed=[@"nested-keyed" retain]; child->selfReference=child;
    ArchiveNode *parent=[[ArchiveNode alloc] init];
    parent->first=[child retain]; parent->second=[child retain];
    parent->keyed=[@"parent-keyed" retain]; parent->selfReference=parent;
    NSKeyedArchiver *coder=[[NSKeyedArchiver alloc] init];
    failures += ![coder allowsKeyedCoding];
    [coder encodeObject:@"top-first"];
    [coder encodeObject:parent];
    [coder encodeObject:0];
    [coder encodeObject:@"top-last"];
    [coder encodeObject:@"escaped" forKey:@"$0"];
    [coder encodeObject:parent forKey:@"shared"];
    [coder finishEncoding];
    id data=[[coder encodedData] retain]; [coder release];
    NSKeyedUnarchiver *reader=[[NSKeyedUnarchiver alloc] initForReadingWithData:data];
    failures += ![reader allowsKeyedCoding];
    failures += ![[reader decodeObject] isEqualToString:@"top-first"];
    ArchiveNode *copy=[[reader decodeObject] retain];
    failures += copy==parent || copy->first!=copy->second || copy->selfReference!=copy;
    failures += ![copy->keyed isEqualToString:@"parent-keyed"];
    ArchiveNode *nested=copy->first;
    failures += nested==child || nested->selfReference!=nested;
    failures += ![nested->first isEqualToString:@"nested-first"];
    failures += ![nested->second isEqualToString:@"nested-last"];
    failures += ![nested->keyed isEqualToString:@"nested-keyed"];
    failures += [reader decodeObject]!=0;
    failures += ![[reader decodeObject] isEqualToString:@"top-last"];
    failures += [reader decodeObject]!=0;
    failures += ![[reader decodeObjectForKey:@"$0"] isEqualToString:@"escaped"];
    failures += [reader decodeObjectForKey:@"shared"]!=copy;
    ArchiveFinishProbe *finish=[[ArchiveFinishProbe alloc] init];
    [reader setDelegate:finish];
    unsigned refs=[copy retainCount],delegateRefs=[finish retainCount];
    [reader finishDecoding]; [reader finishDecoding];
    failures += finish->phase!=2 || finish->failures || [copy retainCount]!=refs;
    failures += [finish retainCount]!=delegateRefs;
    [reader setDelegate:0]; [finish release];
    [reader release]; [data release];
    id rootData=[NSKeyedArchiver archivedDataWithRootObject:parent];
    NSAutoreleasePool *substitutionPool=[[NSAutoreleasePool alloc] init];
    unsigned beforeSubstitution=archiveNodesReleased;
    [NSKeyedUnarchiver setClass:[ArchiveSubstitute class] forClassName:@"ArchiveNode"];
    failures += [NSKeyedUnarchiver classForClassName:@"ArchiveNode"]!=[ArchiveSubstitute class];
    id remapped=[NSKeyedUnarchiver unarchiveObjectWithData:rootData];
    failures += [remapped class]!=[ArchiveSubstitute class];
    reader=[[NSKeyedUnarchiver alloc] initForReadingWithData:rootData];
    [reader setClass:[ArchiveNode class] forClassName:@"ArchiveNode"];
    failures += [reader classForClassName:@"ArchiveNode"]!=[ArchiveNode class];
    failures += [[reader decodeObjectForKey:@"root"] class]!=[ArchiveNode class];
    [reader finishDecoding]; [reader release];
    [NSKeyedUnarchiver setClass:0 forClassName:@"ArchiveNode"];
    failures += [NSKeyedUnarchiver classForClassName:@"ArchiveNode"]!=0;
    [substitutionPool release];
    // Two more decodes of the same graph. Each owns a parent and one child.
    failures += archiveNodesReleased!=beforeSubstitution+4;
    reader=[[NSKeyedUnarchiver alloc] initForReadingWithData:rootData];
    finish=[[ArchiveFinishProbe alloc] init]; finish->clearDelegate=1;
    [reader setDelegate:finish]; [reader finishDecoding]; [reader finishDecoding];
    failures += finish->phase!=1 || finish->failures;
    [reader release]; [finish release];
    reader=[[NSKeyedUnarchiver alloc] initForReadingWithData:rootData];
    id plainDelegate=[[NSObject alloc] init];
    [reader setDelegate:plainDelegate]; [reader finishDecoding];
    [reader release]; [plainDelegate release];
    ArchiveNode *rootCopy=[[NSKeyedUnarchiver unarchiveObjectWithData:rootData] retain];
    failures += rootCopy->first!=rootCopy->second || rootCopy->selfReference!=rootCopy;
    NSArray *numbers=[NSArray arrayWithObjects:[NSNumber numberWithFloat:1.25f],
        [NSNumber numberWithDouble:1e100],[NSNumber numberWithBool:1],
        [NSNumber numberWithLongLong:-9000000000LL],
        [NSNumber numberWithUnsignedLongLong:0xfedcba9876543210ULL],
        [NSNumber numberWithShort:-1234],[NSNumber numberWithUnsignedShort:65535],
        [NSNumber numberWithChar:-100],[NSNumber numberWithUnsignedInt:0xfedcba98U],0];
    NSArray *decoded=[NSKeyedUnarchiver unarchiveObjectWithData:[NSKeyedArchiver archivedDataWithRootObject:numbers]];
    failures += [decoded count]!=9;
    failures += [[decoded objectAtIndex:0] doubleValue]!=1.25;
    failures += [[decoded objectAtIndex:1] doubleValue]!=1e100;
    failures += [[decoded objectAtIndex:2] longLongValue]!=1;
    failures += [[decoded objectAtIndex:3] longLongValue]!=-9000000000LL;
    failures += [[decoded objectAtIndex:4] unsignedLongLongValue]!=0xfedcba9876543210ULL;
    failures += [[decoded objectAtIndex:5] longLongValue]!=-1234;
    failures += [[decoded objectAtIndex:6] unsignedLongLongValue]!=65535;
    failures += [[decoded objectAtIndex:7] longLongValue]!=-100;
    failures += [[decoded objectAtIndex:8] unsignedLongLongValue]!=0xfedcba98U;
    id date=[NSDate dateWithTimeIntervalSinceReferenceDate:-12.75];
    NSArray *dates=[NSArray arrayWithObjects:date,date,
        [NSDate dateWithTimeIntervalSinceReferenceDate:0],
        [NSDate dateWithTimeIntervalSinceReferenceDate:1234567890.125],0];
    NSArray *dateCopies=[NSKeyedUnarchiver unarchiveObjectWithData:[NSKeyedArchiver archivedDataWithRootObject:dates]];
    failures += [dateCopies count]!=4 || [dateCopies objectAtIndex:0]!=[dateCopies objectAtIndex:1];
    failures += [[dateCopies objectAtIndex:0] timeIntervalSinceReferenceDate]!=-12.75;
    failures += [[dateCopies objectAtIndex:2] timeIntervalSinceReferenceDate]!=0;
    failures += [[dateCopies objectAtIndex:3] timeIntervalSinceReferenceDate]!=1234567890.125;
    // Games also supply their own destination and archive several top-level
    // values before writing that same buffer to a save slot.
    NSMutableData *destination=[[NSMutableData alloc] init];
    coder=[[NSKeyedArchiver alloc] initForWritingWithMutableData:destination];
    failures += [destination retainCount]!=2 || [destination length]!=0;
    [coder encodeObject:@"save-slot" forKey:@"name"];
    [coder encodeObject:numbers forKey:@"values"];
    [coder encodeObject:@"sequential"];
    [coder encodeBool:1 forKey:@"$flag"];
    [coder encodeBool:0 forKey:@"false"];
    [coder encodeFloat:-1.25f forKey:@"float"];
    [coder encodeDouble:1e100 forKey:@"double"];
    [coder encodeInteger:-123456 forKey:@"integer"];
    [coder encodeInt32:(-2147483647-1) forKey:@"int32"];
    [coder encodeInt64:9223372036854775807LL forKey:@"int64"];
    failures += [destination length]!=0;
    [coder finishEncoding];
    unsigned savedLength=[destination length];
    failures += savedLength<8 || memcmp([destination bytes],"bplist00",8)!=0;
    [coder finishEncoding];
    failures += [destination length]!=savedLength || [coder encodedData]!=destination;
    [coder release];
    failures += [destination retainCount]!=1;
    reader=[[NSKeyedUnarchiver alloc] initForReadingWithData:destination];
    failures += ![[reader decodeObjectForKey:@"name"] isEqualToString:@"save-slot"];
    failures += [[[reader decodeObjectForKey:@"values"] objectAtIndex:4] unsignedLongLongValue]!=0xfedcba9876543210ULL;
    failures += ![[reader decodeObject] isEqualToString:@"sequential"];
    failures += ![reader decodeBoolForKey:@"$flag"] || [reader decodeBoolForKey:@"false"];
    failures += [reader decodeFloatForKey:@"float"]!=-1.25f;
    failures += [reader decodeDoubleForKey:@"double"]!=1e100;
    failures += [reader decodeIntegerForKey:@"integer"]!=-123456;
    failures += [reader decodeInt32ForKey:@"int32"]!=(-2147483647-1);
    failures += [reader decodeInt64ForKey:@"int64"]!=9223372036854775807LL;
    failures += [reader decodeBoolForKey:@"missing"] || [reader decodeFloatForKey:@"missing"]!=0;
    failures += [reader decodeInt64ForKey:@"missing"]!=0;
    [reader finishDecoding]; [reader release]; [destination release];
    destination=[[NSMutableData alloc] init];
    [destination appendBytes:"prefix" length:6];
    coder=[[NSKeyedArchiver alloc] initForWritingWithMutableData:destination];
    [coder encodeObject:@"value" forKey:@"key"];
    failures += [destination length]!=6;
    [coder finishEncoding]; [coder finishEncoding];
    failures += [destination length]<14 || memcmp([destination bytes],"prefixbplist00",14)!=0;
    [coder release]; [destination release];
    destination=[[NSMutableData alloc] init];
    coder=[[NSKeyedArchiver alloc] initForWritingWithMutableData:destination];
    [coder release]; // An unfinished archive must release its destination too.
    failures += [destination retainCount]!=1 || [destination length]!=0;
    [destination release];
    [parent release]; [child release]; [pool release];
    // Decoded objects retained by the caller must survive the reader and pool.
    failures += ![copy->keyed isEqualToString:@"parent-keyed"];
    failures += ![rootCopy->keyed isEqualToString:@"parent-keyed"];
    [copy release]; [rootCopy release];
    failures += archiveNodesReleased!=10;
    printf("S5LBOX-HLE-ARCHIVE %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned transaction_smoke(void) {
    unsigned failures=0;
    [CATransaction flush];
    failures += [CATransaction animationDuration]!=0.25 || [CATransaction disableActions];
    [CATransaction setAnimationDuration:1.75];
    [CATransaction setDisableActions:1];
    failures += [CATransaction animationDuration]!=1.75 || ![CATransaction disableActions];
    NSObject *value=[[NSObject alloc] init];
    [CATransaction setValue:value forKey:@"custom"];
    failures += [CATransaction valueForKey:@"custom"]!=value || [value retainCount]!=2;
    [CATransaction setValue:value forKey:@"custom"];
    failures += [value retainCount]!=2;
    id timing=[CAMediaTimingFunction functionWithControlPoints:0.1f :0.2f :0.8f :0.9f];
    unsigned references=[timing retainCount];
    [CATransaction setAnimationTimingFunction:timing];
    failures += [CATransaction animationTimingFunction]!=timing || [timing retainCount]!=references+1;
    [CATransaction setAnimationTimingFunction:timing];
    failures += [timing retainCount]!=references+1;
    [CATransaction begin];
    [CATransaction setAnimationDuration:3.0];
    [CATransaction flush];
    failures += [CATransaction animationDuration]!=3.0 || [value retainCount]!=2;
    [CATransaction commit];
    failures += [CATransaction animationDuration]!=1.75 || [CATransaction valueForKey:@"custom"]!=value;
    [CATransaction flush];
    failures += [value retainCount]!=1 || [timing retainCount]!=references;
    failures += [CATransaction animationDuration]!=0.25 || [CATransaction disableActions];
    failures += [CATransaction valueForKey:@"custom"]!=0;
    [CATransaction flush];
    [CATransaction setValue:value forKey:@"custom"];
    failures += [value retainCount]!=2;
    [CATransaction setValue:0 forKey:@"custom"];
    failures += [value retainCount]!=1 || [CATransaction valueForKey:@"custom"]!=0;
    [CATransaction flush]; [value release];
    printf("S5LBOX-HLE-TRANSACTION %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface UIView (TapTracking)
- (void)addGestureRecognizer:(id)gesture;
- (void)removeGestureRecognizer:(id)gesture;
- (id)gestureRecognizers;
@end
@interface UITapGestureRecognizer : NSObject
- (id)initWithTarget:(id)target action:(SEL)action;
- (void)setNumberOfTapsRequired:(unsigned)number;
- (unsigned)numberOfTapsRequired;
- (BOOL)isEnabled;
- (void)setEnabled:(BOOL)enabled;
- (id)view;
@end
static unsigned recognizer_smoke(UIView *view) {
    unsigned failures=0;
    UIView *other=[[UIView alloc] initWithFrame:[view frame]];
    UITapGestureRecognizer *tap=[[UITapGestureRecognizer alloc] initWithTarget:view action:@selector(setNeedsDisplay)];
    unsigned baseline=[tap retainCount];
    failures+=![tap isEnabled] || [tap view]!=0 || [tap numberOfTapsRequired]!=1;
    [tap setNumberOfTapsRequired:2];
    [tap setEnabled:0];
    [view addGestureRecognizer:tap]; [view addGestureRecognizer:tap];
    failures+=[tap numberOfTapsRequired]!=2 || [tap isEnabled] || [tap view]!=view || [tap retainCount]!=baseline+1;
    [other addGestureRecognizer:tap];
    failures+=[view gestureRecognizers]!=0 || [tap view]!=other || [tap retainCount]!=baseline+1;
    [other removeGestureRecognizer:tap];
    failures+=[tap view]!=0 || [tap retainCount]!=baseline;
    [other addGestureRecognizer:tap]; [other release];
    failures+=[tap view]!=0 || [tap retainCount]!=baseline;
    [tap release];
    return failures;
}
static unsigned redraw_smoke(void) {
    unsigned failures=0;
    RedrawView *view=[[RedrawView alloc] initWithFrame:(CGRect){{0,0},{32,24}}];
    failures+=recognizer_smoke(view);
    CALayer *layer=[view layer];
    failures += ![[layer fillMode] isEqualToString:@"removed"];
    [layer setFillMode:@"both"]; failures += ![[layer fillMode] isEqualToString:@"both"];
    [layer setFillMode:0]; failures += ![[layer fillMode] isEqualToString:@"removed"];
    [view setNeedsDisplay]; [layer displayIfNeeded];
    failures += view->draws!=1;
    [view setNeedsDisplayInRect:(CGRect){{0,0},{0,4}}];
    [view setNeedsDisplayInRect:(CGRect){{32,24},{4,4}}];
    [layer displayIfNeeded]; failures += view->draws!=1;
    [view setNeedsDisplayInRect:(CGRect){{1,2},{3,4}}];
    [view setNeedsDisplayInRect:(CGRect){{5,6},{7,8}}];
    failures += view->draws!=1;
    [layer displayIfNeeded]; failures += view->draws!=2;
    failures += view->drawn.size.width!=32 || view->drawn.size.height!=24;
    [layer displayIfNeeded]; failures += view->draws!=2;
    [layer setNeedsDisplayInRect:(CGRect){{-2,-2},{4,4}}];
    [layer displayIfNeeded]; failures += view->draws!=3;
    [view setBounds:(CGRect){{4,37},{32,24}}];
    [view setNeedsDisplay]; [layer displayIfNeeded];
    failures += view->draws!=4 || view->drawn.origin.x!=4 || view->drawn.origin.y!=37;
    [view setBounds:(CGRect){{0,0},{0,24}}];
    [view setNeedsDisplay]; [layer displayIfNeeded];
    failures += view->draws!=4;
    [view setBounds:(CGRect){{0,0},{12,24}}];
    [layer displayIfNeeded];
    failures += view->draws!=5 || view->drawn.size.width!=12;
    [view release];
    failures += ![kCATransition isEqualToString:@"transition"];
    failures += ![kCATransitionFromRight isEqualToString:@"fromRight"];
    failures += ![kCATransitionFromLeft isEqualToString:@"fromLeft"];
    failures += ![kCATransitionFromTop isEqualToString:@"fromTop"];
    failures += ![kCATransitionFromBottom isEqualToString:@"fromBottom"];
    printf("S5LBOX-HLE-REDRAW %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface UIWindow : UIView
- (void)makeKeyAndVisible;
- (void)setWindowLevel:(float)level;
- (float)windowLevel;
@end
extern const float UIWindowLevelNormal, UIWindowLevelStatusBar, UIWindowLevelAlert;
@interface UIFont : NSObject
- (id)initWithCoder:(id)coder;
+ (UIFont *)systemFontOfSize:(float)size;
- (float)pointSize;
- (UIFont *)fontWithSize:(float)size;
@end
@interface NSString (SizedDrawing)
- (CGSize)sizeWithFont:(id)font forWidth:(float)width lineBreakMode:(int)mode;
- (CGSize)sizeWithFont:(id)font minFontSize:(float)min actualFontSize:(float *)actual
             forWidth:(float)width lineBreakMode:(int)mode;
- (CGSize)drawAtPoint:(CGPoint)point forWidth:(float)width withFont:(id)font
            fontSize:(float)size lineBreakMode:(int)mode baselineAdjustment:(int)adjustment;
- (CGSize)drawAtPoint:(CGPoint)point forWidth:(float)width withFont:(id)font
         minFontSize:(float)min actualFontSize:(float *)actual
       lineBreakMode:(int)mode baselineAdjustment:(int)adjustment;
@end
@interface UILabel : UIView
- (void)setEnabled:(BOOL)value;
- (BOOL)isEnabled;
- (void)setHighlighted:(BOOL)value;
- (BOOL)isHighlighted;
- (void)setHighlightedTextColor:(id)color;
- (id)highlightedTextColor;
- (void)sizeToFit;
- (CGSize)sizeThatFits:(CGSize)constraint;
- (UIFont *)font;
- (BOOL)adjustsFontSizeToFitWidth;
- (void)setAdjustsFontSizeToFitWidth:(BOOL)adjusts;
- (float)minimumFontSize;
- (void)setMinimumFontSize:(float)size;
- (int)textAlignment;
- (id)text;
- (void)setText:(id)text;
- (void)setTextColor:(id)color;
- (void)setTextAlignment:(int)alignment;
- (id)shadowColor;
- (void)setShadowColor:(id)color;
- (CGSize)shadowOffset;
- (void)setShadowOffset:(CGSize)offset;
- (void)setNumberOfLines:(int)lines;
- (CGRect)textRectForBounds:(CGRect)rect limitedToNumberOfLines:(int)lines;
- (void)drawTextInRect:(CGRect)rect;
- (void)drawRect:(CGRect)rect;
@end
@interface NSMutableArray : NSArray
- (void)sortUsingDescriptors:(id)descriptors;
- (void)removeAllObjects;
@end
@interface NSSortDescriptor : NSObject
- (id)initWithKey:(id)key ascending:(BOOL)ascending;
- (id)initWithKey:(id)key ascending:(BOOL)ascending selector:(SEL)selector;
+ (id)sortDescriptorWithKey:(id)key ascending:(BOOL)ascending;
+ (id)sortDescriptorWithKey:(id)key ascending:(BOOL)ascending selector:(SEL)selector;
- (id)key;
- (BOOL)ascending;
- (SEL)selector;
- (id)reversedSortDescriptor;
- (int)compareObject:(id)left toObject:(id)right;
@end
@interface UITableViewCell : UIView
- (void)setAccessoryView:(id)view;
- (id)accessoryView;
- (void)setAccessoryType:(int)kind;
- (int)accessoryType;
- (void)setEditing:(BOOL)value;
- (id)initWithCoder:(id)coder;
- (BOOL)isEditing;
- (UILabel *)detailTextLabel;
- (id)initWithStyle:(int)style reuseIdentifier:(id)identifier;
- (id)textLabel;
- (id)contentView;
- (id)backgroundView;
- (id)selectedBackgroundView;
- (void)setBackgroundView:(id)view;
- (void)setSelectedBackgroundView:(id)view;
- (void)setSelected:(BOOL)selected;
- (void)setHighlighted:(BOOL)highlighted;
- (void)setSelectionStyle:(int)style;
- (void)prepareForReuse;
- (BOOL)isSelected;
@end
static unsigned cell_background_smoke(void) {
    unsigned failures=0;
    id pool=[[NSAutoreleasePool alloc] init];
    UITableViewCell *cell=[[UITableViewCell alloc] initWithStyle:0 reuseIdentifier:@"background"];
    UIView *back=[[UIView alloc] initWithFrame:(CGRect){{0,0},{10,10}}];
    UIView *selected=[[UIView alloc] initWithFrame:(CGRect){{0,0},{10,10}}];
    failures += [cell backgroundView]!=0 || [cell selectedBackgroundView]!=0;
    [cell setBackgroundView:back]; [cell setSelectedBackgroundView:selected];
    failures += [cell backgroundView]!=back || [back superview]!=cell;
    failures += [cell selectedBackgroundView]!=selected || [selected superview]!=0;
    unsigned refs=[back retainCount]; [cell setBackgroundView:back];
    failures += [back retainCount]!=refs;
    [cell setSelected:1]; failures += [selected superview]!=cell;
    NSArray *children=[cell subviews];
    failures += [children objectAtIndex:0]!=back;
    unsigned contentIndex=0,selectedIndex=0;
    for(unsigned i=0;i<[children count];i++) {
        if([children objectAtIndex:i]==[cell contentView])contentIndex=i;
        if([children objectAtIndex:i]==selected)selectedIndex=i;
    }
    failures += !selectedIndex || selectedIndex>=contentIndex;
    [cell setFrame:(CGRect){{0,0},{180,60}}]; [cell layoutSubviews];
    CGRect frame=[back frame]; failures += frame.size.width!=180 || frame.size.height!=60;
    frame=[selected frame]; failures += frame.size.width!=180 || frame.size.height!=60;
    [cell setAccessoryType:3]; [cell layoutSubviews];
    failures += [cell accessoryType]!=3 || [[cell contentView] frame].size.width>=180;
    UIView *accessory=[[UIView alloc] initWithFrame:(CGRect){{0,0},{32,20}}];
    [cell setAccessoryView:accessory]; [cell layoutSubviews];
    failures += [cell accessoryView]!=accessory || [accessory superview]!=cell;
    failures += [accessory frame].origin.y!=20 || [accessory frame].origin.x!=138;
    [cell setEditing:1]; [cell layoutSubviews];
    failures += [accessory superview]!=0 || [[cell contentView] frame].size.width!=180;
    [cell setEditing:0]; [cell layoutSubviews];
    failures += [accessory superview]!=cell;
    [cell setAccessoryView:0]; [cell setAccessoryType:0]; [accessory release];
    [cell setSelected:0]; failures += [selected superview]!=0;
    [cell setHighlighted:1]; failures += [selected superview]!=cell;
    [cell setSelectionStyle:0]; failures += [selected superview]!=0;
    [cell setSelectionStyle:1]; failures += [selected superview]!=cell;
    [cell prepareForReuse]; failures += [selected superview]!=0 || [cell isSelected];
    [cell setBackgroundView:0]; failures += [back superview]!=0 || [cell backgroundView]!=0;
    [cell setSelected:1]; [cell setSelectedBackgroundView:back];
    failures += [selected superview]!=0 || [back superview]!=cell;
    [pool release];
    [cell release];
    failures += [back retainCount]!=1 || [selected retainCount]!=1 || [back superview]!=0;
    [back release]; [selected release];
    for (int style=1;style<=2;style++) {
        UITableViewCell *value=[[UITableViewCell alloc] initWithStyle:style reuseIdentifier:0];
        [value layoutSubviews];
        UILabel *title=[value textLabel],*detail=[value detailTextLabel];
        failures += [title textAlignment]!=(style==1?0:2) || [detail textAlignment]!=(style==1?2:0);
        failures += [title frame].origin.x+[title frame].size.width>=[detail frame].origin.x;
        failures += [detail frame].size.width<=[title frame].size.width;
        [value release];
    }
    printf("S5LBOX-HLE-CELL-BACKGROUND %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface UITableView : UIView
- (BOOL)isEditing;
- (void)setEditing:(BOOL)editing animated:(BOOL)animated;
- (BOOL)allowsSelectionDuringEditing;
- (void)setAllowsSelectionDuringEditing:(BOOL)enabled;
- (id)initWithFrame:(CGRect)frame style:(int)style;
- (void)setDataSource:(id)source;
- (void)setDelegate:(id)delegate;
- (void)reloadData;
- (int)numberOfSections;
- (int)numberOfRowsInSection:(int)section;
- (id)dequeueReusableCellWithIdentifier:(id)identifier;
- (id)cellForRowAtIndexPath:(id)path;
- (id)indexPathForSelectedRow;
- (id)visibleCells;
- (CGSize)contentSize;
- (void)setContentOffset:(CGPoint)offset;
- (void)selectRowAtIndexPath:(id)path animated:(BOOL)animated scrollPosition:(int)position;
- (void)deselectRowAtIndexPath:(id)path animated:(BOOL)animated;
- (void)touchesBegan:(id)touches withEvent:(id)event;
- (void)touchesMoved:(id)touches withEvent:(id)event;
- (void)touchesEnded:(id)touches withEvent:(id)event;
- (void)touchesCancelled:(id)touches withEvent:(id)event;
@end
@interface TableSource : NSObject { @public unsigned created,selected; }
@end
@implementation TableSource
- (int)numberOfSectionsInTableView:(id)table { (void)table; return 2; }
- (int)tableView:(id)table numberOfRowsInSection:(int)section { (void)table; (void)section; return 1000; }
- (float)tableView:(id)table heightForRowAtIndexPath:(NSIndexPath *)path {
    (void)table; return [path section] ? 44.0f : 22.0f;
}
- (id)tableView:(UITableView *)table cellForRowAtIndexPath:(NSIndexPath *)path {
    UITableViewCell *cell=[table dequeueReusableCellWithIdentifier:@"fixture"];
    if (!cell) { cell=[[[UITableViewCell alloc] initWithStyle:0 reuseIdentifier:@"fixture"] autorelease]; created++; }
    char label[48]; snprintf(label,sizeof(label),"row %d/%d",[path section],[path row]);
    [[cell textLabel] setText:[NSString stringWithUTF8String:label]];
    return cell;
}
- (void)tableView:(id)table didSelectRowAtIndexPath:(id)path { (void)table; (void)path; selected++; }
@end
@interface TableTouch : NSObject { @public CGPoint point,previous; }
@end
@implementation TableTouch
- (CGPoint)locationInView:(id)view { (void)view; return point; }
- (CGPoint)previousLocationInView:(id)view { (void)view; return previous; }
@end
@interface UIControl : UIView
- (void)touchesMoved:(id)touches withEvent:(id)event;
- (void)addTarget:(id)target action:(SEL)action forControlEvents:(unsigned)events;
- (void)removeTarget:(id)target action:(SEL)action forControlEvents:(unsigned)events;
- (void)sendActionsForControlEvents:(unsigned)events;
- (unsigned)allControlEvents;
- (int)contentHorizontalAlignment;
- (void)setContentHorizontalAlignment:(int)value;
- (void)setContentVerticalAlignment:(int)value;
- (void)touchesBegan:(id)touches withEvent:(id)event;
- (void)touchesEnded:(id)touches withEvent:(id)event;
- (void)touchesCancelled:(id)touches withEvent:(id)event;
- (void)cancelTrackingWithEvent:(id)event;
- (BOOL)isTracking;
- (BOOL)isHighlighted;
- (BOOL)isEnabled;
- (void)setEnabled:(BOOL)enabled;
- (void)setSelected:(BOOL)selected;
- (void)setHighlighted:(BOOL)highlighted;
@end
@interface UIButton : UIControl
- (void)setContentEdgeInsets:(UIEdgeInsets)inset;
- (void)setImageEdgeInsets:(UIEdgeInsets)inset;
- (void)setTitleEdgeInsets:(UIEdgeInsets)inset;
- (UIEdgeInsets)imageEdgeInsets;
+ (id)buttonWithType:(int)type;
- (void)setTitle:(id)title forState:(unsigned)state;
- (void)setImage:(id)image forState:(unsigned)state;
- (id)imageView;
- (id)titleLabel;
- (void)setTitleShadowColor:(id)color forState:(unsigned)state;
- (id)titleShadowColorForState:(unsigned)state;
- (id)currentTitleShadowColor;
- (CGSize)titleShadowOffset;
- (void)setTitleShadowOffset:(CGSize)offset;
@end
extern void *CGColorSpaceCreateDeviceRGB(void);
extern unsigned CGColorGetNumberOfComponents(id color);
extern const float *CGColorGetComponents(id color);
extern float CGColorGetAlpha(id color);
extern id CGColorCreateCopyWithAlpha(id color,float alpha);
extern void CGColorRelease(id color);
extern void CGColorSpaceRelease(void *space);
extern void *CGBitmapContextCreate(void *data,unsigned width,unsigned height,unsigned bits,unsigned stride,void *space,unsigned bitmapInfo);
extern void CGContextRelease(void *context);
extern void CGContextSaveGState(void *context);
extern void CGContextFillRect(void *context,CGRect rect);
extern void CGContextClearRect(void *context,CGRect rect);
extern void CGContextSetRGBFillColor(void *context,float r,float g,float b,float a);
extern _Bool CGColorEqualToColor(id first,id second);
extern void CGContextRestoreGState(void *context);
extern void CGContextTranslateCTM(void *,float,float);
extern void CGContextScaleCTM(void *,float,float);
extern void CGContextSetShouldAntialias(void *context,_Bool enabled);
extern void CGContextSetAllowsAntialiasing(void *context,_Bool enabled);
typedef struct {float a,b,c,d,tx,ty;} TextTransform;
extern id CGFontCreateWithFontName(id name);
extern void CGFontRelease(id font);
extern _Bool CGFontGetGlyphsForUnichars(id font,const unsigned short *,unsigned short *,unsigned);
extern int CGFontGetUnitsPerEm(id font);
extern _Bool CGFontGetGlyphAdvances(id font,const unsigned short *,unsigned,int *);
extern void CGContextSetFont(void *,id font);
extern void CGContextSetFontSize(void *,float);
extern void CGContextSetTextPosition(void *,float,float);
extern CGPoint CGContextGetTextPosition(void *);
extern void CGContextSetTextMatrix(void *,TextTransform);
extern TextTransform CGContextGetTextMatrix(void *);
extern void CGContextSetTextDrawingMode(void *,int);
extern void CGContextSetCharacterSpacing(void *,float);
extern void CGContextShowGlyphs(void *,const unsigned short *,unsigned);
extern void CGContextShowGlyphsAtPoint(void *,float,float,const unsigned short *,unsigned);

static unsigned glyph_smoke(void) {
    unsigned failures=0;
    unsigned char pixels[96*44*4]={0};
    void *space=CGColorSpaceCreateDeviceRGB();
    void *context=CGBitmapContextCreate(pixels,96,44,8,96*4,space,1);
    id font=CGFontCreateWithFontName(@"Helvetica-Bold");
    if (!context || !font) return 1;
    const unsigned short chars[]={'A',' '}; unsigned short glyphs[2]={0}; int advances[2]={0};
    failures += !CGFontGetGlyphsForUnichars(font,chars,glyphs,2);
    failures += !CGFontGetGlyphAdvances(font,glyphs,2,advances);
    int units=CGFontGetUnitsPerEm(font);
    failures += units<1 || advances[0]<1 || advances[1]<1;
    CGContextSetFont(context,font); CGContextSetFontSize(context,20); CGFontRelease(font);
    CGContextSetRGBFillColor(context,1,0,0,1);
    CGContextSaveGState(context);
    CGContextSetTextDrawingMode(context,3);
    CGContextSetCharacterSpacing(context,1.5f);
    CGContextSetTextMatrix(context,(TextTransform){0,1,-1,0,2,4});
    CGContextShowGlyphs(context,glyphs,2);
    CGPoint point=CGContextGetTextPosition(context);
    float dy=(advances[0]+advances[1])*20.0f/units+3.0f;
    failures += point.x!=2 || point.y<4+dy-0.001f || point.y>4+dy+0.001f;
    unsigned ink=0;
    for (unsigned i=3;i<sizeof pixels;i+=4) if (pixels[i]) ink++;
    failures += ink!=0;
    CGContextRestoreGState(context);
    TextTransform m=CGContextGetTextMatrix(context);
    failures += m.b!=1 || m.tx!=point.x || m.ty!=point.y;
    CGContextSetTextMatrix(context,(TextTransform){1,0,0,1,12,0});
    CGContextShowGlyphsAtPoint(context,5,15,glyphs,1);
    point=CGContextGetTextPosition(context);
    float end=5+advances[0]*20.0f/units;
    failures += point.y!=15 || point.x<end-0.001f || point.x>end+0.001f;
    for (unsigned i=3;i<sizeof pixels;i+=4) if (pixels[i]) ink++;
    failures += ink<8;
    CGContextSetTextPosition(context,8,17);
    point=CGContextGetTextPosition(context);
    failures += point.x!=8 || point.y!=17;
    CGContextRelease(context); CGColorSpaceRelease(space);
    printf("S5LBOX-HLE-GLYPHS %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
extern void UIGraphicsPushContext(void *context);
extern void UIGraphicsPopContext(void);
static unsigned text_shadow_smoke(void) {
    unsigned failures=0;
    id pool=[[NSAutoreleasePool alloc] init];
    id cyan=[UIColor colorWithHue:0.5f saturation:1 brightness:0.5f alpha:0.25f];
    const float *hsb=CGColorGetComponents([cyan CGColor]);
    failures += !hsb || hsb[0]!=0 || hsb[1]!=0.5f || hsb[2]!=0.5f || hsb[3]!=0.25f;
    id red=[[UIColor colorWithRed:1 green:0 blue:0 alpha:1] retain];
    id blue=[[UIColor colorWithRed:0 green:0 blue:1 alpha:1] retain];
    id color=CGColorCreateCopyWithAlpha([red CGColor],0.25f);
    const float *values=CGColorGetComponents(color);
    failures += CGColorGetNumberOfComponents(color)!=4 || CGColorGetComponents(color)!=values;
    failures += !values || values[0]!=1 || values[1]!=0 || values[2]!=0 || values[3]!=0.25f;
    failures += CGColorGetAlpha(color)!=0.25f || CGColorGetAlpha([red CGColor])!=1;
    CGColorRelease(color);
    UILabel *label=[[UILabel alloc] initWithFrame:(CGRect){{0,0},{100,50}}];
    UILabel *fit=[[UILabel alloc] initWithFrame:(CGRect){{5,8},{0,0}}];
    [fit setText:@"Draw"];
    [fit sizeToFit];
    CGRect before=[fit frame];
    failures += before.origin.x!=5 || before.origin.y!=8 || before.size.width<=0 || before.size.height<=0;
    CGRect area={{5,8},{200,50}};
    [fit setTextAlignment:2];
    CGRect ink=[fit textRectForBounds:area limitedToNumberOfLines:1];
    failures += ink.size.width!=before.size.width || ink.size.height!=before.size.height;
    failures += ink.origin.x+ink.size.width!=205 || ink.origin.y*2+ink.size.height!=66;
    [fit setTextAlignment:1];
    ink=[fit textRectForBounds:area limitedToNumberOfLines:1];
    failures += ink.origin.x*2+ink.size.width!=210;
    area.size.width=8;
    failures += [fit textRectForBounds:area limitedToNumberOfLines:1].size.width!=8;
    [fit setText:@"Draw into a bitmap"]; [fit sizeToFit];
    failures += [fit frame].size.width<=before.size.width || [fit frame].size.height!=before.size.height;
    [fit release];
    CGSize offset=[label shadowOffset];
    failures += [label shadowColor]!=0 || offset.width!=0 || offset.height!=-1;
    [label setText:@"H"]; [label setTextColor:[UIColor whiteColor]];
    unsigned char plain[100*50*4],shadow[100*50*4];
    void *space=CGColorSpaceCreateDeviceRGB();
    void *context=CGBitmapContextCreate(shadow,100,50,8,400,space,1);
    UIGraphicsPushContext(context);
    memset(shadow,0,sizeof(shadow)); [label drawRect:[label bounds]];
    memcpy(plain,shadow,sizeof(plain));
    memset(shadow,0,sizeof(shadow)); [label drawTextInRect:[label bounds]];
    failures += memcmp(plain,shadow,sizeof(plain))!=0;
    CGContextSaveGState(context); CGContextSetShouldAntialias(context,0);
    memset(shadow,0,sizeof(shadow)); [label drawRect:[label bounds]];
    failures += !memcmp(plain,shadow,sizeof(plain));
    for (unsigned i=3;i<sizeof(shadow);i+=4) failures += shadow[i]!=0 && shadow[i]!=255;
    CGContextRestoreGState(context);
    memset(shadow,0,sizeof(shadow)); [label drawRect:[label bounds]];
    failures += memcmp(plain,shadow,sizeof(plain))!=0;
    CGContextSaveGState(context); CGContextSetAllowsAntialiasing(context,0);
    CGContextRestoreGState(context);
    memset(shadow,0,sizeof(shadow)); [label drawRect:[label bounds]];
    failures += !memcmp(plain,shadow,sizeof(plain));
    CGContextSetAllowsAntialiasing(context,1);
    [label setShadowColor:red]; [label setShadowOffset:(CGSize){30,0}];
    unsigned refs=[red retainCount]; [label setShadowColor:red];
    failures += [red retainCount]!=refs || [label shadowColor]!=red;
    for(unsigned lines=0;lines<=1;lines++) {
        [label setNumberOfLines:lines];
        memset(shadow,0,sizeof(shadow)); [label drawRect:[label bounds]];
        unsigned foreground=0,cast=0;
        for(unsigned y=0;y<50;y++) for(unsigned x=0;x<100;x++) {
            unsigned i=(y*100+x)*4;
            if(shadow[i+3] && shadow[i]==shadow[i+1] && shadow[i]==shadow[i+2]) foreground++;
            if(shadow[i]>0 && shadow[i+1]==0 && shadow[i+2]==0) {
                cast++;
                failures += x<30;
                if(x>=30) failures += shadow[i+3]!=plain[i-30*4+3];
            }
        }
        failures += !foreground || !cast;
    }
    [label setShadowColor:0];
    memset(shadow,0,sizeof(shadow)); [label drawRect:[label bounds]];
    failures += memcmp(shadow,plain,sizeof(plain))!=0;
    failures+=![label isEnabled] || [label isHighlighted] || [label highlightedTextColor]!=0;
    [label setEnabled:0];
    memset(shadow,0,sizeof(shadow)); [label drawRect:[label bounds]];
    failures+=[label isEnabled] || memcmp(shadow,plain,sizeof(plain))==0;
    [label setEnabled:1];
    id highlight=[UIColor colorWithRed:0 green:1 blue:0 alpha:1];
    [label setHighlightedTextColor:highlight]; [label setHighlighted:1];
    memset(shadow,0,sizeof(shadow)); [label drawRect:[label bounds]];
    failures+=![label isHighlighted] || [label highlightedTextColor]!=highlight || memcmp(shadow,plain,sizeof(plain))==0;
    [label setHighlighted:0]; [label setHighlightedTextColor:0];
    UIFont *font=[label font];
    failures += [label adjustsFontSizeToFitWidth] || [[font fontWithSize:9] pointSize]!=9;
    [label setText:@"Long line of text"];
    memset(plain,0,sizeof(plain)); memset(shadow,0,sizeof(shadow));
    [label drawRect:[label bounds]]; memcpy(plain,shadow,sizeof(plain));
    [label setAdjustsFontSizeToFitWidth:1]; [label setMinimumFontSize:8];
    memset(shadow,0,sizeof(shadow)); [label drawRect:[label bounds]];
    failures += ![label adjustsFontSizeToFitWidth] || [label minimumFontSize]!=8;
    failures += [label font]!=font || !memcmp(shadow,plain,sizeof(plain));
    memset(plain,0,sizeof(plain)); failures += !memcmp(shadow,plain,sizeof(plain));
    UIGraphicsPopContext(); CGContextRelease(context); CGColorSpaceRelease(space);
    [label release];

    UIButton *button=[[UIButton alloc] initWithFrame:(CGRect){{0,0},{100,50}}];
    [button setTitleShadowOffset:(CGSize){2,-3}];
    offset=[button titleShadowOffset];
    failures += offset.width!=2 || offset.height!=-3;
    offset=[[button titleLabel] shadowOffset];
    failures += offset.width!=2 || offset.height!=-3;
    failures += [button currentTitleShadowColor]!=0;
    [button setTitleShadowColor:red forState:0];
    [button setHighlighted:1];
    failures += [button currentTitleShadowColor]!=red || [[button titleLabel] shadowColor]!=red;
    [button setTitleShadowColor:blue forState:1];
    failures += [button currentTitleShadowColor]!=blue || [[button titleLabel] shadowColor]!=blue;
    refs=[blue retainCount]; [button setTitleShadowColor:blue forState:1];
    failures += [blue retainCount]!=refs;
    [button setTitleShadowColor:0 forState:1];
    failures += [button currentTitleShadowColor]!=red;
    [button setHighlighted:0]; [button setSelected:1];
    [button setTitleShadowColor:blue forState:4];
    failures += [button currentTitleShadowColor]!=blue;
    [button setEnabled:0];
    [button setTitleShadowColor:blue forState:6];
    failures += [button currentTitleShadowColor]!=blue;
    [button setTitleShadowColor:0 forState:0];
    failures += [button titleShadowColorForState:0]!=0;
    [button release]; [pool release];
    failures += [red retainCount]!=1 || [blue retainCount]!=1;
    [red release]; [blue release];
    printf("S5LBOX-HLE-TEXT-SHADOW %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface UIImage : NSObject
+ (id)imageWithCGImage:(void *)image;
+ (id)imageWithData:(id)data;
- (void *)CGImage;
- (CGSize)size;
- (float)scale;
- (void)drawAtPoint:(CGPoint)point;
- (void)drawInRect:(CGRect)rect blendMode:(int)mode alpha:(float)alpha;
- (void)drawAtPoint:(CGPoint)point blendMode:(int)mode alpha:(float)alpha;
@end
extern NSData *UIImagePNGRepresentation(id image);
@interface UIImageView : UIView
- (id)image;
- (void)setAnimationImages:(id)frames;
- (int)animationRepeatCount;
- (void)setAnimationRepeatCount:(int)count;
- (void)startAnimating;
- (void)stopAnimating;
- (BOOL)isAnimating;
- (id)initWithImage:(id)image;
@end
@interface InputReceiver : UIView { @public unsigned presses; }
@end
@implementation InputReceiver
- (void)touchesBegan:(id)touches withEvent:(id)event { presses++; }
@end
@interface InputOverlay : UIImageView { @public unsigned swallowed; }
@end
@implementation InputOverlay
- (void)touchesBegan:(id)touches withEvent:(id)event { swallowed++; }
@end
static unsigned passive_view_smoke(void) {
    unsigned failures=0;
    CGRect frame={{0,0},{100,100}}; CGPoint point={10,10};
    InputReceiver *root=[[InputReceiver alloc] initWithFrame:frame];
    InputOverlay *overlay=[[InputOverlay alloc] initWithFrame:frame];
    [root addSubview:overlay];
    failures += ![root isUserInteractionEnabled] || [overlay isUserInteractionEnabled];
    id hit=[root hitTest:point withEvent:0];
    failures += hit!=root;
    [hit touchesBegan:0 withEvent:0];
    failures += root->presses!=1 || overlay->swallowed;
    [overlay setUserInteractionEnabled:1];
    hit=[root hitTest:point withEvent:0]; failures += hit!=overlay;
    [hit touchesBegan:0 withEvent:0];
    failures += root->presses!=1 || overlay->swallowed!=1;
    [overlay setUserInteractionEnabled:0];
    UILabel *label=[[UILabel alloc] initWithFrame:frame]; [root addSubview:label];
    failures += [label isUserInteractionEnabled] || [root hitTest:point withEvent:0]!=root;
    [label setUserInteractionEnabled:1]; failures += [root hitTest:point withEvent:0]!=label;
    UIImageView *image=[[UIImageView alloc] initWithImage:0];
    failures += [image isUserInteractionEnabled];
    [image setUserInteractionEnabled:1]; failures += ![image isUserInteractionEnabled];
    [image release]; [label release]; [overlay release]; [root release];
    printf("S5LBOX-HLE-PASSIVE-INPUT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface NSSet : NSObject
- (void)makeObjectsPerformSelector:(SEL)selector;
- (void)makeObjectsPerformSelector:(SEL)selector withObject:(id)argument;
+ (id)setWithObject:(id)object;
+ (id)setWithObjects:(id)first,...;
+ (id)setWithSet:(id)objects;
- (id)allObjects;
- (id)member:(id)object;
- (unsigned)count;
- (BOOL)containsObject:(id)object;
@end
@interface NSMutableSet : NSSet
- (void)addObject:(id)object;
- (void)removeObject:(id)object;
- (void)removeAllObjects;
- (void)minusSet:(id)other;
- (void)intersectSet:(id)other;
@end
@interface NSCountedSet : NSMutableSet
- (unsigned)countForObject:(id)object;
@end
@interface UIBarButtonItem : NSObject
- (id)initWithCoder:(id)coder;
- (int)tag;
- (int)style;
- (id)initWithTitle:(id)title style:(int)style target:(id)target action:(SEL)action;
- (id)initWithBarButtonSystemItem:(int)item target:(id)target action:(SEL)action;
- (id)initWithCustomView:(id)view;
- (void)setTitle:(id)title;
- (id)title;
- (void)setEnabled:(BOOL)enabled;
- (BOOL)isEnabled;
- (void)setWidth:(float)width;
- (float)width;
- (id)target;
- (void)setTarget:(id)target;
- (SEL)action;
- (void)setAction:(SEL)action;
@end
@interface UIToolbar : UIView
- (id)initWithCoder:(id)coder;
- (int)barStyle;
- (BOOL)isTranslucent;
- (id)tintColor;
- (id)items;
- (void)setItems:(id)items;
- (void)setItems:(id)items animated:(BOOL)animated;
- (void)sizeToFit;
- (CGSize)sizeThatFits:(CGSize)size;
@end
@interface ToolbarTarget : UIView { @public unsigned calls; id sender; UIToolbar *toolbar; BOOL clear; }
@end
@implementation ToolbarTarget
- (BOOL)canBecomeFirstResponder { return 1; }
- (void)pressed:(id)item { calls++; sender=item; if (clear) [toolbar setItems:0]; }
@end
static void toolbar_click(UIControl *button) {
    [button retain];
    TableTouch *touch=[[TableTouch alloc] init]; touch->point=(CGPoint){4,4};
    id touches=[NSSet setWithObject:touch];
    [button touchesBegan:touches withEvent:0]; [button touchesEnded:touches withEvent:0];
    [touch release]; [button release];
}
@interface UISegmentedControl : UIControl
- (id)initWithItems:(id)items;
- (int)selectedSegmentIndex;
- (void)setSelectedSegmentIndex:(int)index;
- (unsigned)numberOfSegments;
- (void)setSegmentedControlStyle:(int)style;
- (void)setTintColor:(id)tint;
- (void)setMomentary:(BOOL)flag;
- (void)setEnabled:(BOOL)enabled forSegmentAtIndex:(unsigned)index;
- (void)setWidth:(float)width forSegmentAtIndex:(unsigned)index;
- (void)insertSegmentWithTitle:(id)title atIndex:(unsigned)index animated:(BOOL)animated;
- (void)removeSegmentAtIndex:(unsigned)index animated:(BOOL)animated;
- (void)removeAllSegments;
- (id)titleForSegmentAtIndex:(unsigned)index;
@end
static unsigned segment_smoke(void) {
    unsigned failures=0;
    UISegmentedControl *control=[[UISegmentedControl alloc]
        initWithItems:[NSArray arrayWithObjects:@"Slow",@"Fast",0]];
    [control setFrame:(CGRect){{0,0},{160,32}}];
    [control setSegmentedControlStyle:2];
    [control setTintColor:[UIColor colorWithRed:0 green:0.3f blue:0.8f alpha:1]];
    [control setWidth:50 forSegmentAtIndex:0];
    ToolbarTarget *target=[[ToolbarTarget alloc] init];
    [control addTarget:target action:@selector(pressed:) forControlEvents:1u<<12];
    failures += [control numberOfSegments]!=2 || [control selectedSegmentIndex]!=-1;
    [control setSelectedSegmentIndex:0];
    [[control layer] displayIfNeeded];
    failures += target->calls!=0 || [control selectedSegmentIndex]!=0;
    TableTouch *touch=[[TableTouch alloc] init]; touch->point=(CGPoint){65,15};
    id touches=[NSSet setWithObject:touch];
    [control setEnabled:0 forSegmentAtIndex:1];
    [control touchesBegan:touches withEvent:0]; [control touchesEnded:touches withEvent:0];
    failures += [control selectedSegmentIndex]!=0 || target->calls || [control isTracking];
    [control setEnabled:1 forSegmentAtIndex:1];
    [control touchesBegan:touches withEvent:0]; [control touchesCancelled:touches withEvent:0];
    failures += target->calls || [control isTracking];
    for (int repeat=0; repeat<2; repeat++) {
        [control touchesBegan:touches withEvent:0]; [control touchesEnded:touches withEvent:0];
    }
    failures += [control selectedSegmentIndex]!=1 || target->sender!=control || target->calls!=1;
    [control insertSegmentWithTitle:@"Off" atIndex:0 animated:0];
    failures += [control selectedSegmentIndex]!=2 || ![[control titleForSegmentAtIndex:2] isEqualToString:@"Fast"];
    [control removeSegmentAtIndex:2 animated:0];
    failures += [control selectedSegmentIndex]!=-1 || [control numberOfSegments]!=2;
    [control setMomentary:1];
    toolbar_click(control);
    failures += target->calls!=2 || [control selectedSegmentIndex]!=-1;
    [control removeAllSegments];
    failures += [control numberOfSegments]!=0;
    [control release]; [target release]; [touch release];
    return failures;
}
@interface UISlider : UIControl
- (float)value;
- (void)setValue:(float)v;
- (void)setValue:(float)v animated:(BOOL)animated;
- (float)minimumValue;
- (void)setMinimumValue:(float)v;
- (float)maximumValue;
- (void)setMaximumValue:(float)v;
- (BOOL)isContinuous;
- (void)setContinuous:(BOOL)continuous;
- (CGRect)trackRectForBounds:(CGRect)bounds;
- (CGRect)thumbRectForBounds:(CGRect)bounds trackRect:(CGRect)track value:(float)value;
@end
static unsigned slider_smoke(void) {
    unsigned failures=0;
    UISlider *slider=[[UISlider alloc] initWithFrame:(CGRect){{0,0},{223,30}}];
    ToolbarTarget *target=[[ToolbarTarget alloc] init];
    [slider addTarget:target action:@selector(pressed:) forControlEvents:(1<<12)];
    failures += [slider minimumValue]!=0 || [slider maximumValue]!=1 || ![slider isContinuous];
    [slider setMinimumValue:-2.0f];
    [slider setMaximumValue:2.0f];
    [slider setValue:5 animated:0];
    failures += [slider value]!=2 || target->calls;
    [slider setValue:0];
    CGRect track=[slider trackRectForBounds:[slider bounds]];
    CGRect thumb=[slider thumbRectForBounds:[slider bounds] trackRect:track value:[slider value]];
    failures += thumb.origin.x!=100 || track.size.width!=200;
    [[slider layer] displayIfNeeded];
    TableTouch *touch=[[TableTouch alloc] init]; touch->point=(CGPoint){112,15};
    id touches=[NSSet setWithObject:touch];
    [slider touchesBegan:touches withEvent:0];
    failures += ![slider isTracking] || ![slider isHighlighted];
    touch->point.x=162;
    [slider touchesMoved:touches withEvent:0];
    failures += [slider value]!=1 || target->calls!=1 || target->sender!=slider;
    [slider touchesEnded:touches withEvent:0];
    failures += [slider isTracking] || target->calls!=1;
    [slider setContinuous:0];
    [slider touchesBegan:touches withEvent:0];
    touch->point.x=-18;
    [slider touchesMoved:touches withEvent:0];
    failures += [slider value]!=-2 || target->calls!=1;
    [slider touchesEnded:touches withEvent:0];
    failures += target->calls!=2;
    touch->point.x=11;
    [slider touchesBegan:touches withEvent:0];
    [slider touchesCancelled:touches withEvent:0];
    failures += [slider isTracking] || target->calls!=2;
    [slider setEnabled:0];
    [slider touchesBegan:touches withEvent:0];
    failures += [slider isTracking] || target->calls!=2;
    [slider setMinimumValue:6];
    failures += [slider value]!=6 || [slider maximumValue]!=6;
    [[slider layer] displayIfNeeded];
    [touch release]; [target release]; [slider release];
    printf("S5LBOX-HLE-SLIDER %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface UIDevice : NSObject
- (BOOL)isProximityMonitoringEnabled;
- (void)setProximityMonitoringEnabled:(BOOL)enabled;
- (BOOL)proximityState;
+ (id)currentDevice;
- (id)systemVersion;
@end
@interface UINavigationItem : NSObject
- (id)initWithTitle:(id)title;
- (id)title;
- (void)setTitleView:(id)view;
- (void)setRightBarButtonItem:(id)item;
- (void)setHidesBackButton:(BOOL)value animated:(BOOL)animated;
@end
@interface UINavigationBar : UIView
- (id)topItem;
- (id)backItem;
- (NSArray *)items;
- (void)pushNavigationItem:(id)item animated:(BOOL)animated;
- (id)popNavigationItemAnimated:(BOOL)animated;
@end
@interface UIViewController : NSObject
- (id)initWithNibName:(id)name bundle:(id)bundle;
- (id)nibName;
- (id)nibBundle;
- (UIView *)view;
- (BOOL)isViewLoaded;
- (void)setTitle:(id)title;
- (id)title;
- (UINavigationItem *)navigationItem;
- (id)navigationController;
- (id)tabBarController;
- (id)tabBarItem;
- (void)setTabBarItem:(id)item;
- (void)setHidesBottomBarWhenPushed:(BOOL)value;
- (id)parentViewController;
- (id)modalViewController;
- (id)presentingViewController;
- (void)presentModalViewController:(id)child animated:(BOOL)animated;
- (void)dismissModalViewControllerAnimated:(BOOL)animated;
- (id)editButtonItem;
- (BOOL)isEditing;
- (void)viewDidLoad;
- (void)viewDidAppear:(BOOL)animated;
- (void)viewDidDisappear:(BOOL)animated;
@end
@interface UINavigationController : UIViewController
- (id)initWithRootViewController:(id)vc;
- (UINavigationBar *)navigationBar;
- (void)setNavigationBarHidden:(BOOL)value animated:(BOOL)animated;
- (BOOL)isNavigationBarHidden;
- (void)setToolbarHidden:(BOOL)value animated:(BOOL)animated;
- (BOOL)isToolbarHidden;
- (void)pushViewController:(id)vc animated:(BOOL)animated;
- (id)popViewControllerAnimated:(BOOL)animated;
- (NSArray *)popToRootViewControllerAnimated:(BOOL)animated;
- (id)topViewController;
- (NSArray *)viewControllers;
- (void)setViewControllers:(id)controllers animated:(BOOL)animated;
@end
@interface NavigationProbe : UIViewController { @public unsigned loaded,appear,disappear; }
@end
@implementation NavigationProbe
- (void)viewDidLoad { [super viewDidLoad]; loaded++; }
- (void)viewDidAppear:(BOOL)animated { [super viewDidAppear:animated]; appear++; }
- (void)viewDidDisappear:(BOOL)animated { [super viewDidDisappear:animated]; disappear++; }
@end

static unsigned navigation_smoke(void) {
    unsigned failures=0;
    failures += ![[[UIDevice currentDevice] systemVersion] isEqualToString:@"3.1.3"];
    [[UIDevice currentDevice] setProximityMonitoringEnabled:1];
    failures += [[UIDevice currentDevice] isProximityMonitoringEnabled] || [[UIDevice currentDevice] proximityState];
    NavigationProbe *root=[[NavigationProbe alloc] init], *detail=[[NavigationProbe alloc] init];
    [root setTitle:@"Root"];
    UINavigationController *nav=[[UINavigationController alloc] initWithRootViewController:root];
    UINavigationBar *bar=[nav navigationBar];
    failures += [nav topViewController]!=root || [root navigationController]!=nav ||
                [root isViewLoaded] || [bar topItem]!=[root navigationItem] || [bar backItem]!=0;
    UIView *container=[nav view];
    failures += !container || [[root view] superview]!=container || root->loaded!=1 || root->appear!=1;
    CGRect frame=[[root view] frame];
    failures += frame.origin.y!=44 || frame.size.height!=[container frame].size.height-44;
    [nav setNavigationBarHidden:1 animated:1];
    failures += ![nav isNavigationBarHidden] || [[root view] frame].origin.y!=0;
    [nav setNavigationBarHidden:0 animated:0];
    [nav setToolbarHidden:0 animated:0];
    failures += [nav isToolbarHidden] || [[root view] frame].size.height!=frame.size.height-44;
    [nav setToolbarHidden:1 animated:1];
    [nav pushViewController:detail animated:1];
    [detail setTitle:@"Detail"];
    failures += [detail parentViewController]!=nav || [[nav viewControllers] count]!=2 ||
        ![[[bar topItem] title] isEqualToString:@"Detail"] || [bar backItem]!=[root navigationItem] ||
        [[root view] superview]!=0 || root->disappear!=1 || detail->appear!=1;
    ToolbarTarget *target=[[ToolbarTarget alloc] initWithFrame:(CGRect){{0,0},{32,32}}];
    UIBarButtonItem *action=[[UIBarButtonItem alloc] initWithTitle:@"Edit" style:0 target:target action:@selector(pressed:)];
    [[detail navigationItem] setRightBarButtonItem:action];
    UIToolbar *row=[[bar subviews] objectAtIndex:0];
    failures += [[row subviews] count]!=2;
    toolbar_click([[row subviews] objectAtIndex:1]);
    failures += target->calls!=1 || target->sender!=action;
    [[detail navigationItem] setHidesBackButton:1 animated:1];
    failures += [[row subviews] count]!=1;
    [[detail navigationItem] setHidesBackButton:0 animated:0];
    toolbar_click([[row subviews] objectAtIndex:0]);
    failures += [nav topViewController]!=root || [detail navigationController]!=0 ||
        detail->disappear!=1 || root->appear!=2 || root->loaded!=1 || [bar backItem]!=0;
    failures += [nav popViewControllerAnimated:1]!=0;
    [[detail navigationItem] setRightBarButtonItem:0];
    [action release]; [target release];
    [nav pushViewController:detail animated:0];
    NSArray *removed=[nav popToRootViewControllerAnimated:0];
    failures += [removed count]!=1 || [removed objectAtIndex:0]!=detail || detail->loaded!=1;
    [[root navigationItem] setRightBarButtonItem:[root editButtonItem]];
    toolbar_click([[row subviews] objectAtIndex:0]);
    failures += ![root isEditing] || ![[[root editButtonItem] title] isEqualToString:@"Done"];
    toolbar_click([[row subviews] objectAtIndex:0]);
    failures += [root isEditing] || ![[[root editButtonItem] title] isEqualToString:@"Edit"];
    UIView *host=[[UIView alloc] initWithFrame:(CGRect){{0,0},{320,480}}];
    [host addSubview:container];
    unsigned appearances=detail->appear;
    [root presentModalViewController:detail animated:1];
    failures += [root modalViewController]!=detail || [nav modalViewController]!=detail ||
        [detail presentingViewController]!=nav || ![container isHidden] ||
        [[detail view] superview]!=host || detail->appear!=appearances+1;
    [detail dismissModalViewControllerAnimated:1];
    failures += [root modalViewController]!=0 || [detail parentViewController]!=0 ||
        [container isHidden] || [[detail view] superview]!=0;
    [root presentModalViewController:detail animated:0];
    [root dismissModalViewControllerAnimated:0];
    failures += [nav modalViewController]!=0 || [container isHidden];
    [host release];
    [nav release];
    failures += [root navigationController]!=0;
    [root release]; [detail release];
    UINavigationBar *standalone=[[UINavigationBar alloc] initWithFrame:(CGRect){{0,0},{320,44}}];
    UINavigationItem *item=[[UINavigationItem alloc] initWithTitle:@"Standalone"];
    [standalone pushNavigationItem:item animated:0];
    failures += [standalone topItem]!=item || [standalone popNavigationItemAnimated:1]!=item;
    failures += [[standalone items] count]!=0;
    [item release]; [standalone release];
    printf("S5LBOX-HLE-NAVIGATION %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

static unsigned toolbar_smoke(void) {
    unsigned failures=0;
    ToolbarTarget *target=[[ToolbarTarget alloc] initWithFrame:(CGRect){{0,0},{320,480}}];
    UIToolbar *bar=[[UIToolbar alloc] initWithFrame:(CGRect){{0,400},{320,44}}];
    target->toolbar=bar; [target addSubview:bar];
    NSMutableString *title=[@"First" mutableCopy];
    UIBarButtonItem *first=[[UIBarButtonItem alloc] initWithTitle:title style:0 target:target action:@selector(pressed:)];
    [title setString:@"Changed"]; [title release];
    failures += ![[first title] isEqualToString:@"First"] || ![first isEnabled];
    failures += [first target]!=target || [first action]!=@selector(pressed:) || [target retainCount]!=1;
    UIBarButtonItem *space=[[UIBarButtonItem alloc] initWithBarButtonSystemItem:5 target:0 action:0];
    UIBarButtonItem *last=[[UIBarButtonItem alloc] initWithBarButtonSystemItem:0 target:target action:@selector(pressed:)];
    failures += [space action]!=0;
    [first setWidth:50]; [last setWidth:60];
    [bar setItems:[NSArray arrayWithObjects:first,space,last,0] animated:1];
    NSArray *views=[bar subviews];
    failures += [[bar items] count]!=3 || [views count]!=2;
    CGRect a=[[views objectAtIndex:0] frame],b=[[views objectAtIndex:1] frame];
    failures += a.origin.x!=6 || a.size.width!=50 || b.origin.x!=254 || b.size.width!=60;
    toolbar_click([views objectAtIndex:0]);
    failures += target->calls!=1 || target->sender!=first;
    [first setEnabled:0];
    views=[bar subviews]; failures += [[views objectAtIndex:0] isEnabled];
    toolbar_click([views objectAtIndex:0]); failures += target->calls!=1;
    [first setEnabled:1]; [first setAction:0];
    toolbar_click([[bar subviews] objectAtIndex:0]); failures += target->calls!=1;
    [first setAction:@selector(pressed:)]; [first setTarget:0];
    toolbar_click([[bar subviews] objectAtIndex:0]);
    failures += target->calls!=2 || target->sender!=first;
    [target becomeFirstResponder];
    toolbar_click([[bar subviews] objectAtIndex:0]); failures += target->calls!=3;
    [target resignFirstResponder];
    [bar setFrame:(CGRect){{0,400},{200,44}}];
    b=[[[bar subviews] objectAtIndex:1] frame]; failures += b.origin.x!=134;
    UIView *custom=[[UIView alloc] initWithFrame:(CGRect){{0,0},{40,20}}];
    UIBarButtonItem *customItem=[[UIBarButtonItem alloc] initWithCustomView:custom];
    [bar setItems:[NSArray arrayWithObjects:customItem,0]];
    failures += [[[bar subviews] objectAtIndex:0] superview]!=bar || [custom superview]!=bar;
    a=[custom frame]; failures += a.origin.y!=12 || a.size.width!=40 || a.size.height!=20;
    [bar setItems:[NSArray arrayWithObjects:first,0]];
    failures += [custom superview]!=0;
    [first setTarget:target]; target->clear=1;
    toolbar_click([[bar subviews] objectAtIndex:0]);
    failures += target->calls!=4 || [bar items]!=0 || [[bar subviews] count]!=0;
    CGSize fit=[bar sizeThatFits:(CGSize){123,456}]; failures += fit.width!=123 || fit.height!=44;
    [bar sizeToFit]; failures += [bar frame].size.height!=44;
    [bar setItems:[NSArray arrayWithObjects:first,0]];
    [bar removeFromSuperview]; [bar release];
    // Items may outlive a toolbar; notifications must not reference freed views.
    [first setTitle:@"After removal"];
    [customItem release]; [custom release]; [first release]; [space release]; [last release]; [target release];
    printf("S5LBOX-HLE-TOOLBAR %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface ToolbarArchive : NSObject { @public NSDictionary *values; }
@end
@implementation ToolbarArchive
- (id)decodeObjectForKey:(id)key { return [values objectForKey:key]; }
- (BOOL)containsValueForKey:(id)key { return [values objectForKey:key]!=0; }
- (BOOL)decodeBoolForKey:(id)key { return [[values objectForKey:key] longValue]!=0; }
- (int)decodeIntForKey:(id)key { return [[values objectForKey:key] longValue]; }
- (int)decodeIntegerForKey:(id)key { return [[values objectForKey:key] longValue]; }
- (float)decodeFloatForKey:(id)key { return [[values objectForKey:key] doubleValue]; }
- (CGRect)decodeCGRectForKey:(id)key { return (CGRect){{0,0},{320,44}}; }
- (CGPoint)decodeCGPointForKey:(id)key { return (CGPoint){160,22}; }
@end
@interface UITabBarItem : NSObject
- (id)initWithTitle:(id)title image:(id)image tag:(int)tag;
- (id)initWithTabBarSystemItem:(int)kind tag:(int)tag;
- (id)initWithCoder:(id)coder;
- (id)title;
- (int)tag;
- (BOOL)isEnabled;
- (void)setEnabled:(BOOL)enabled;
- (id)badgeValue;
- (void)setBadgeValue:(id)value;
@end
@interface UITabBar : UIView
- (id)initWithCoder:(id)coder;
- (NSArray *)items;
- (void)setItems:(NSArray *)items animated:(BOOL)animated;
- (id)selectedItem;
- (void)setSelectedItem:(id)item;
- (void)setDelegate:(id)value;
@end
@interface UITabBarController : UIViewController
- (id)initWithCoder:(id)coder;
- (UITabBar *)tabBar;
- (void)setViewControllers:(id)controllers;
- (id)selectedViewController;
- (unsigned)selectedIndex;
- (void)setSelectedIndex:(unsigned)index;
- (void)setDelegate:(id)delegate;
@end
@interface TabDelegate : NSObject {
    @public unsigned attempted,selected,standalone; BOOL allow;
}
@end
@implementation TabDelegate
- (BOOL)tabBarController:(id)tabs shouldSelectViewController:(id)child {
    attempted += tabs && child;
    return allow;
}
- (void)tabBarController:(UITabBarController *)tabs didSelectViewController:(id)child {
    selected += [tabs selectedViewController]==child;
}
- (void)tabBar:(UITabBar *)bar didSelectItem:(id)item {
    standalone += [bar selectedItem]==item;
}
@end

static unsigned tab_smoke(void) {
    unsigned failures=0;
    TabDelegate *delegate=[[TabDelegate alloc] init];
    UITabBarItem *first=[[UITabBarItem alloc] initWithTitle:@"First" image:0 tag:7];
    ToolbarArchive *coder=[[ToolbarArchive alloc] init];
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:@"Other",@"UITitle",
        [NSNumber numberWithInt:5],@"UITag",@"12",@"UIBadgeValue",0];
    UITabBarItem *other=[[UITabBarItem alloc] initWithCoder:coder];
    failures += [other tag]!=5 || ![[other badgeValue] isEqualToString:@"12"] || ![other isEnabled];
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:
        [NSArray arrayWithObjects:first,other,0],@"UIItems",delegate,@"UIDelegate",0];
    UITabBar *bar=[[UITabBar alloc] initWithCoder:coder];
    [bar setSelectedItem:first];
    failures += [bar selectedItem]!=first || delegate->standalone!=0;
    [other setEnabled:0];
    [(UIControl *)[[bar subviews] objectAtIndex:1] sendActionsForControlEvents:64];
    failures += delegate->standalone!=0 || [bar selectedItem]!=first;
    [other setEnabled:1];
    [(UIControl *)[bar hitTest:(CGPoint){211,23} withEvent:0] sendActionsForControlEvents:64];
    failures += delegate->standalone!=1 || [bar selectedItem]!=other;
    [bar setItems:[NSArray arrayWithObjects:first,0] animated:1];
    failures += [bar selectedItem]!=0 || [[bar subviews] count]!=1;
    [bar release];
    [other setBadgeValue:0];

    NavigationProbe *root=[[NavigationProbe alloc] init], *second=[[NavigationProbe alloc] init];
    UINavigationController *nav=[[UINavigationController alloc] initWithRootViewController:root];
    [nav setTabBarItem:first];
    [second setTitle:@"Second"];
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:
        [NSArray arrayWithObjects:nav,second,0],@"UIChildViewControllers",0];
    UITabBarController *tabs=[[UITabBarController alloc] initWithCoder:coder];
    [tabs setDelegate:delegate];
    failures += [tabs selectedViewController]!=nav || [tabs selectedIndex] || [second isViewLoaded];
    failures += [root tabBarController]!=tabs || [nav parentViewController]!=tabs;
    UIView *view=[tabs view];
    bar=[tabs tabBar];
    failures += [bar superview]!=view || [bar selectedItem]!=first || [[bar items] count]!=2;
    failures += [[nav view] frame].size.height+49!=[view bounds].size.height;
    failures += ![[[second tabBarItem] title] isEqualToString:@"Second"];
    [second setTabBarItem:other];
    failures += [[bar items] objectAtIndex:1]!=other;
    [(UIControl *)[[bar subviews] objectAtIndex:1] sendActionsForControlEvents:64];
    failures += [bar selectedItem]!=first || delegate->attempted!=1 || delegate->selected!=0;
    delegate->allow=1;
    [(UIControl *)[[bar subviews] objectAtIndex:1] sendActionsForControlEvents:64];
    failures += delegate->selected!=1 || [tabs selectedIndex]!=1 || [bar selectedItem]!=other;
    failures += [[second view] superview]!=view || second->loaded!=1 || second->appear!=1;
    [tabs setViewControllers:[NSArray arrayWithObjects:second,nav,0]];
    failures += [tabs selectedIndex]!=0 || [tabs selectedViewController]!=second;
    [tabs setSelectedIndex:1];
    failures += [tabs selectedViewController]!=nav || delegate->selected!=1 || second->disappear!=1;
    UIViewController *detail=[[UIViewController alloc] init];
    [detail setHidesBottomBarWhenPushed:1];
    [nav pushViewController:detail animated:0];
    failures += ![bar isHidden] || [[nav view] frame].size.height!=[view bounds].size.height;
    [nav popViewControllerAnimated:0];
    failures += [bar isHidden];
    [detail release];

    UIView *moving=[[UIView alloc] initWithFrame:(CGRect){{0,0},{10,10}}];
    [UIView beginAnimations:@"first" context:0];
    [moving setFrame:(CGRect){{5,5},{20,20}}];
    [UIView commitAnimations];
    [UIView beginAnimations:@"second" context:0];
    [UIView setAnimationBeginsFromCurrentState:1];
    [moving setFrame:(CGRect){{10,10},{30,30}}];
    [UIView commitAnimations];
    failures += [moving frame].origin.x!=10 || [moving frame].size.width!=30;
    [[moving layer] removeAllAnimations]; [moving release];
    [UIView beginAnimations:@"turn" context:0];
    [UIView setAnimationTransition:1 forView:view cache:1];
    [UIView commitAnimations];
    [[view layer] removeAllAnimations];
    [tabs setViewControllers:0];
    failures += [bar selectedItem]!=0 || [[bar items] count]!=0 || [root tabBarController]!=0;
    [tabs release]; [nav release]; [root release]; [second release];
    [first release]; [other release]; [coder release]; [delegate release];
    printf("S5LBOX-HLE-TABS %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface UIRuntimeEventConnection : NSObject
- (id)initWithCoder:(id)coder;
- (void)connect;
@end
static unsigned toolbar_archive_smoke(void) {
    unsigned failures=0;
    ToolbarArchive *coder=[[ToolbarArchive alloc] init];
    NSMutableString *title=[@"Loaded" mutableCopy];
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:title,@"UITitle",
        [NSNumber numberWithBool:0],@"UIEnabled",[NSNumber numberWithInt:7],@"UITag",
        [NSNumber numberWithInt:1],@"UIStyle",[NSNumber numberWithFloat:50],@"UIWidth",0];
    UIBarButtonItem *item=[[UIBarButtonItem alloc] initWithCoder:coder];
    [title setString:@"Changed"]; [title release];
    failures += ![[item title] isEqualToString:@"Loaded"] || [item isEnabled];
    failures += [item tag]!=7 || [item style]!=1 || [item width]!=50;
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:[NSNumber numberWithBool:1],@"UIIsSystemItem",
        [NSNumber numberWithInt:5],@"UISystemItem",0];
    UIBarButtonItem *space=[[UIBarButtonItem alloc] initWithCoder:coder];
    failures += ![space isEnabled];
    UIView *custom=[[UIView alloc] initWithFrame:(CGRect){{0,0},{40,20}}];
    coder->values=[NSDictionary dictionaryWithObject:custom forKey:@"UICustomView"];
    UIBarButtonItem *customItem=[[UIBarButtonItem alloc] initWithCoder:coder];
    id tint=[UIColor whiteColor];
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:[NSArray arrayWithObjects:item,space,customItem,0],@"UIItems",
        [NSNumber numberWithInt:2],@"UIBarStyle",tint,@"UITintColor",0];
    UIToolbar *bar=[[UIToolbar alloc] initWithCoder:coder];
    failures += [bar barStyle]!=2 || ![bar isTranslucent] || [bar tintColor]!=tint;
    failures += [[bar items] count]!=3 || [[bar subviews] count]!=2 || [custom superview]!=bar;
    CGRect frame=[custom frame]; failures += frame.origin.x!=274 || frame.origin.y!=12;
    ToolbarTarget *target=[[ToolbarTarget alloc] initWithFrame:(CGRect){{0,0},{320,480}}];
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:target,@"UIDestination",item,@"UISource",
        @"pressed:",@"UILabel",[NSNumber numberWithInt:64],@"UIEventMask",0];
    unsigned references=[target retainCount];
    UIRuntimeEventConnection *connection=[[UIRuntimeEventConnection alloc] initWithCoder:coder];
    [connection connect]; [connection release];
    failures += [target retainCount]!=references || [item target]!=target || [item action]!=@selector(pressed:);
    toolbar_click([[bar subviews] objectAtIndex:0]); failures += target->calls!=0;
    [item setEnabled:1]; toolbar_click([[bar subviews] objectAtIndex:0]);
    failures += target->calls!=1 || target->sender!=item;
    [bar release]; [item release]; [space release]; [customItem release];
    [custom release]; [target release]; [coder release];
    printf("S5LBOX-HLE-TOOLBAR-ARCHIVE %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
extern void *CGBitmapContextCreateImage(void *context);
extern void CGImageRelease(void *image);
@interface UIProgressView : UIView
- (id)initWithCoder:(id)coder;
- (BOOL)isHidden;
- (id)initWithProgressViewStyle:(int)style;
- (float)progress;
- (void)setProgress:(float)progress;
- (int)progressViewStyle;
- (void)setProgressViewStyle:(int)style;
- (CGSize)sizeThatFits:(CGSize)size;
- (void)drawRect:(CGRect)rect;
@end
static unsigned progress_view_smoke(void) {
    unsigned failures=0;
    UIProgressView *view=[[UIProgressView alloc] initWithFrame:(CGRect){{0,0},{100,9}}];
    failures += [view progress]!=0 || [view progressViewStyle]!=0 || [view isUserInteractionEnabled];
    [view setProgress:-0.5f]; failures += [view progress]!=0;
    [view setProgress:2.0f]; failures += [view progress]!=1;
    [view setProgress:0.5f]; failures += [view progress]!=0.5f;
    CGSize size=[view sizeThatFits:(CGSize){210,40}]; failures += size.width!=210 || size.height<=0;
    // Check actual pixels across an empty, half-filled and full track. Drawing
    // must replace old progress when moving backwards, and survive resizing.
    unsigned char pixels[100*9*4];
    void *space=CGColorSpaceCreateDeviceRGB();
    void *context=CGBitmapContextCreate(pixels,100,9,8,400,space,1);
    UIGraphicsPushContext(context);
    memset(pixels,0,sizeof(pixels));
    [view drawRect:(CGRect){{0,0},{100,9}}];
    unsigned char *left=pixels+(4*100+20)*4, *right=pixels+(4*100+80)*4;
    failures += left[2]<=left[0] || right[0]!=right[2] || left[3]!=255 || right[3]!=255;
    [view setProgress:1]; [view drawRect:(CGRect){{0,0},{100,9}}];
    failures += right[2]<=right[0];
    [view setProgress:0]; [view drawRect:(CGRect){{0,0},{100,9}}];
    failures += left[0]!=left[2];
    [view setFrame:(CGRect){{0,0},{50,9}}]; [view setProgress:0.5f];
    memset(pixels,0,sizeof(pixels)); [view drawRect:(CGRect){{0,0},{50,9}}];
    failures += left[2]<=left[0] || right[3]!=0;
    UIGraphicsPopContext(); CGContextRelease(context); CGColorSpaceRelease(space); [view release];
    view=[[UIProgressView alloc] initWithProgressViewStyle:1];
    failures += [view progressViewStyle]!=1 || [view progress]!=0;
    [view release];
    ToolbarArchive *coder=[[ToolbarArchive alloc] init];
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:@"Helvetica-Bold",@"UIFontName",
        [NSNumber numberWithFloat:15.5f],@"UIFontPointSize",0];
    UIFont *font=[[UIFont alloc] initWithCoder:coder];
    UIFont *copy=[font copy];
    [font release];
    failures += !copy || [copy pointSize]!=15.5f || [[copy fontWithSize:12] pointSize]!=12;
    [copy release];
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:[NSNumber numberWithFloat:0.75f],@"UIProgress",
        [NSNumber numberWithInt:1],@"UIProgressViewStyle",[NSNumber numberWithBool:1],@"UIHidden",0];
    view=[[UIProgressView alloc] initWithCoder:coder];
    failures += [view progress]!=0.75f || [view progressViewStyle]!=1 || ![view isHidden];
    [view release];
    coder->values=[NSDictionary dictionary]; view=[[UIProgressView alloc] initWithCoder:coder];
    failures += [view progress]!=0 || [view progressViewStyle]!=0;
    [view release]; [coder release];
    printf("S5LBOX-HLE-PROGRESS-VIEW %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
typedef struct {
    unsigned version;
    const void *(*getBytePointer)(void *);
    void (*releaseBytePointer)(void *,const void *);
    unsigned (*getBytesAtPosition)(void *,void *,long long,unsigned);
    void (*releaseInfo)(void *);
} DirectCallbacks;
extern void *CGDataProviderCreateDirect(void *,long long,const DirectCallbacks *);
extern void *CGDataProviderRetain(void *);
extern void CGDataProviderRelease(void *);
extern NSData *CGDataProviderCopyData(void *);
typedef struct {
    unsigned pointers,reads,pointerReleases,infoReleases,available,position,failed;
    BOOL fallback;
} ProviderState;
static const char providerBytes[]="0123456789abcdef";
static const void *provider_pointer(void *opaque) {
    ProviderState *state=opaque; state->pointers++;
    return state->fallback?0:providerBytes;
}
static void provider_release_pointer(void *opaque,const void *pointer) {
    ProviderState *state=opaque; state->pointerReleases++;
    state->failed += pointer!=providerBytes || state->infoReleases!=0;
}
static unsigned provider_read(void *opaque,void *buffer,long long position,unsigned count) {
    ProviderState *state=opaque; state->reads++;
    state->failed += position!=state->position || position<0;
    if(position<0 || (unsigned long long)position>=state->available) return 0;
    unsigned n=state->available-(unsigned)position;
    if(n>count)n=count;
    if(n>3)n=3; // Deliberately return short reads across the 64-bit offset ABI.
    memcpy(buffer,providerBytes+position,n); state->position+=(unsigned)n;
    return n;
}
static void provider_release_info(void *opaque) { ((ProviderState *)opaque)->infoReleases++; }
static unsigned provider_smoke(void) {
    unsigned failures=0;
    DirectCallbacks callbacks={0,provider_pointer,provider_release_pointer,provider_read,provider_release_info};
    ProviderState direct={0}; direct.available=16;
    void *provider=CGDataProviderCreateDirect(&direct,16,&callbacks);
    failures += provider==0 || direct.pointers || direct.reads || direct.infoReleases;
    NSData *copy=CGDataProviderCopyData(provider);
    failures += [copy length]!=16 || memcmp([copy bytes],providerBytes,16)!=0;
    failures += direct.pointers!=1 || direct.reads!=0;
    CGDataProviderRetain(provider); CGDataProviderRelease(provider);
    failures += direct.pointerReleases || direct.infoReleases;
    CGDataProviderRelease(provider);
    failures += direct.pointerReleases!=1 || direct.infoReleases!=1 || direct.failed;
    failures += memcmp([copy bytes],providerBytes,16)!=0; [copy release];
    ProviderState fallback={0}; fallback.fallback=1; fallback.available=7;
    provider=CGDataProviderCreateDirect(&fallback,16,&callbacks);
    copy=CGDataProviderCopyData(provider);
    failures += [copy length]!=7 || memcmp([copy bytes],providerBytes,7)!=0;
    [copy release]; CGDataProviderRelease(provider);
    failures += fallback.pointers!=1 || fallback.reads!=4 || fallback.pointerReleases || fallback.infoReleases!=1 || fallback.failed;
    ProviderState positional={0}; positional.available=16;
    callbacks.getBytePointer=0;
    provider=CGDataProviderCreateDirect(&positional,16,&callbacks);
    copy=CGDataProviderCopyData(provider);
    failures += [copy length]!=16 || memcmp([copy bytes],providerBytes,16)!=0;
    [copy release]; CGDataProviderRelease(provider);
    failures += positional.reads!=6 || positional.pointerReleases || positional.infoReleases!=1 || positional.failed;
    ProviderState unread={0}; unread.available=16;
    provider=CGDataProviderCreateDirect(&unread,16,&callbacks); CGDataProviderRelease(provider);
    failures += unread.reads || unread.pointers || unread.pointerReleases || unread.infoReleases!=1;
    failures += CGDataProviderCreateDirect(&unread,-1,&callbacks)!=0;
    callbacks.version=1;
    failures += CGDataProviderCreateDirect(&unread,16,&callbacks)!=0;
    callbacks.version=0; callbacks.getBytesAtPosition=0;
    failures += CGDataProviderCreateDirect(&unread,16,&callbacks)!=0;
    failures += unread.infoReleases!=1;
    return failures;
}
typedef struct { unsigned location,length; } NSRange;
@interface NSArray (ArrayRangeTests)
- (id)subarrayWithRange:(NSRange)range;
- (unsigned)indexOfObjectIdenticalTo:(id)object;
@end
@interface NSMutableArray (ArrayRangeTests)
- (void)exchangeObjectAtIndex:(unsigned)index withObjectAtIndex:(unsigned)other;
- (void)removeObjectsInRange:(NSRange)range;
- (void)removeObject:(id)object;
- (void)removeObjectIdenticalTo:(id)object;
- (void)removeLastObject;
- (void)removeObjectsInArray:(id)array;
@end
@interface UITextField : UIControl
- (id)background;
- (void)setBackground:(id)image;
- (void)setLeftView:(id)view;
- (void)setRightView:(id)view;
- (void)setLeftViewMode:(int)mode;
- (void)setRightViewMode:(int)mode;
- (id)leftView;
- (id)rightView;
- (void)setDelegate:(id)delegate;
- (void)setText:(id)text;
- (id)text;
- (BOOL)resignFirstResponder;
- (void)setPlaceholder:(id)text;
- (id)placeholder;
- (void)setSecureTextEntry:(BOOL)value;
- (BOOL)isSecureTextEntry;
- (void)insertText:(id)text;
- (void)deleteBackward;
- (BOOL)hasText;
- (BOOL)becomeFirstResponder;
- (BOOL)isFirstResponder;
@end
@interface UITextView : UIScrollView
- (void)setEditable:(BOOL)editable;
- (BOOL)isEditable;
- (void)setText:(id)text;
- (id)text;
- (void)setSelectedRange:(NSRange)selection;
- (NSRange)selectedRange;
- (void)setKeyboardType:(int)type;
- (int)keyboardType;
- (void)setReturnKeyType:(int)type;
- (int)returnKeyType;
- (BOOL)becomeFirstResponder;
- (BOOL)isFirstResponder;
- (BOOL)endEditing:(BOOL)force;
- (void)insertText:(id)text;
- (void)deleteBackward;
@end
@interface EditingProbe : NSObject {
@public unsigned began,changed,ended;
    NSRange last;
    BOOL holdFocus;
}
@end
@implementation EditingProbe
- (BOOL)textView:(id)view shouldChangeTextInRange:(NSRange)range replacementText:(id)input {
    (void)view;
    last=range;
    return ![input isEqualToString:@"!"];
}
- (void)textViewDidBeginEditing:(id)view { (void)view; began++; }
- (void)textViewDidChange:(id)view { (void)view; changed++; }
- (BOOL)textViewShouldEndEditing:(id)view { (void)view; return !holdFocus; }
- (void)textViewDidEndEditing:(id)view { (void)view; ended++; }
@end
@interface UISearchBar : UIView
- (id)initWithCoder:(id)coder;
- (void)setDelegate:(id)delegate;
- (id)text;
- (id)prompt;
- (id)placeholder;
- (BOOL)showsCancelButton;
- (BOOL)becomeFirstResponder;
- (BOOL)isFirstResponder;
- (BOOL)resignFirstResponder;
@end
@interface SearchProbe : NSObject { @public unsigned changed,searched,cancelled; }
@end
@implementation SearchProbe
- (void)searchBar:(id)bar textDidChange:(id)value {
    if ([[bar text] isEqualToString:value]) changed++;
}
- (void)searchBarSearchButtonClicked:(id)bar { (void)bar; searched++; }
- (void)searchBarCancelButtonClicked:(id)bar { (void)bar; cancelled++; }
@end
static unsigned search_bar_smoke(void) {
    unsigned failures=0;
    ToolbarArchive *coder=[[ToolbarArchive alloc] init];
    coder->values=[NSDictionary dictionaryWithObjectsAndKeys:@"Find",@"UIPlaceholder",
        @"Title",@"UIPrompt",[NSNumber numberWithBool:1],@"UIShowsCancelButton",0];
    UISearchBar *bar=[[UISearchBar alloc] initWithCoder:coder];
    failures += ![[bar placeholder] isEqualToString:@"Find"] || ![bar showsCancelButton];
    failures += ![[bar prompt] isEqualToString:@"Title"];
    SearchProbe *delegate=[[SearchProbe alloc] init];
    [bar setDelegate:delegate];
    UITextField *field=[[bar subviews] objectAtIndex:0];
    UIControl *cancel=[[bar subviews] objectAtIndex:2];
    failures += [cancel isHidden] || ![bar becomeFirstResponder] || ![field isFirstResponder];
    [field insertText:@"\n"];
    failures += delegate->searched!=0;
    [field insertText:@"word"];
    [field insertText:@"\n"];
    failures += ![[bar text] isEqualToString:@"word"] || delegate->changed!=1 || delegate->searched!=1;
    [cancel sendActionsForControlEvents:64];
    failures += delegate->cancelled!=1 || ![bar resignFirstResponder] || [bar isFirstResponder];
    [bar setDelegate:0]; [bar release]; [delegate release]; [coder release];
    printf("S5LBOX-HLE-SEARCH-BAR %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned text_input_smoke(void) {
    unsigned failures=0;
    id pool=[[NSAutoreleasePool alloc] init];
    EditingProbe *probe=[[EditingProbe alloc] init];
    CGRect frame={{0,0},{160,48}};
    UITextView *view=[[UITextView alloc] initWithFrame:frame];
    UITextField *field=[[UITextField alloc] initWithFrame:frame];
    [view setDelegate:probe];
    [view setKeyboardType:7];
    [view setReturnKeyType:9];
    failures += [view keyboardType]!=7 || [view returnKeyType]!=9 || ![view isEditable];
    [view setEditable:0];
    failures += [view becomeFirstResponder];
    [view insertText:@"x"];
    failures += ![[view text] isEqualToString:@""];
    [view setEditable:1];
    failures += ![view becomeFirstResponder] || ![view isFirstResponder] || probe->began!=1;
    [view setText:@"a\U0001f600b"];
    [view setSelectedRange:(NSRange){1,2}];
    [view insertText:@"!"];
    failures += probe->changed!=0 || ![[view text] isEqualToString:@"a\U0001f600b"];
    [view insertText:@"e\u0301"];
    failures += [view selectedRange].location!=3 || [view selectedRange].length!=0;
    failures += probe->last.location!=1 || probe->last.length!=2;
    [view deleteBackward];
    failures += ![[view text] isEqualToString:@"ab"] || probe->changed!=2;
    [view insertText:@"\n"];
    failures += ![[view text] isEqualToString:@"a\nb"] || [view selectedRange].location!=2;
    probe->holdFocus=1;
    failures += [view endEditing:0] || [field becomeFirstResponder] || ![view isFirstResponder];
    failures += ![view endEditing:1] || [view isFirstResponder] || probe->ended!=1;
    UIView *icon=[[UIView alloc] initWithFrame:(CGRect){{0,0},{16,16}}];
    UIView *suffix=[[UIView alloc] initWithFrame:(CGRect){{0,0},{24,12}}];
    [field setLeftView:icon]; [field setRightView:suffix];
    [field setLeftViewMode:3]; [field setRightViewMode:1];
    [field layoutSubviews];
    failures += [field leftView]!=icon || [field rightView]!=suffix;
    failures += [icon isHidden] || ![suffix isHidden] || [icon frame].origin.y!=16;
    [field setPlaceholder:@"Name"];
    [field setSecureTextEntry:1];
    failures += ![field isSecureTextEntry] || ![[field placeholder] isEqualToString:@"Name"] || [field hasText];
    failures += ![field becomeFirstResponder];
    failures += [suffix isHidden] || [suffix frame].origin.x!=136 || [suffix frame].origin.y!=18;
    [field insertText:@"z\U0001f600"];
    [field deleteBackward];
    failures += ![[field text] isEqualToString:@"z"] || ![field hasText];
    [field deleteBackward]; [field deleteBackward];
    failures += [field hasText];
    // Place the caret in a secure field without deriving positions from real glyph widths.
    TableTouch *touch=[[TableTouch alloc] init]; touch->point=(CGPoint){0,12};
    id touches=[NSSet setWithObject:touch];
    [field setText:@"A\U0001f600"];
    [field touchesBegan:touches withEvent:0];
    [field insertText:@"x"];
    failures += ![[field text] isEqualToString:@"xA\U0001f600"];
    [field deleteBackward];
    failures += ![[field text] isEqualToString:@"A\U0001f600"];
    touch->point=(CGPoint){96,12};
    [field touchesBegan:touches withEvent:0]; [field deleteBackward];
    failures += ![[field text] isEqualToString:@"A"];
    [field insertText:@"e\u0301"]; [field deleteBackward];
    failures += ![[field text] isEqualToString:@"A"];
    UILabel *display=[[field subviews] objectAtIndex:0];
    failures += ![[display text] isEqualToString:@"\u2022"];
    [field setSecureTextEntry:0];
    [field setText:@"A very long input that extends beyond the field"];
    void *space=CGColorSpaceCreateDeviceRGB();
    unsigned char pixels[160*48*4];
    void *context=CGBitmapContextCreate(pixels,160,48,8,640,space,1);
    UIGraphicsPushContext(context);
    memset(pixels,0,sizeof(pixels)); [display drawTextInRect:[display bounds]];
    // A two-pixel insertion point stays within the field even after horizontal scrolling.
    unsigned height=0;
    int end=(int)[display bounds].size.width-1;
    if (end>0 && end<160) {
        for (int y=0;y<48;++y) {
            unsigned char *p=pixels+(160*y+end)*4;
            if (p[2]>p[0] && p[3]) height++;
        }
    }
    failures += height<4;
    UIGraphicsPopContext(); CGContextRelease(context); CGColorSpaceRelease(space);
    [touch release];
    failures += ![view becomeFirstResponder] || [field isFirstResponder];
    failures += ![suffix isHidden];
    [field setLeftView:0]; [field setRightView:0];
    failures += [field leftView]!=0 || [field rightView]!=0;
    [icon release]; [suffix release];
    [view setEditable:0];
    failures += [view isFirstResponder] || probe->ended!=2;
    [view setDelegate:0]; [field release]; [view release]; [probe release];
    failures += search_bar_smoke();
    [pool release];
    printf("S5LBOX-HLE-TEXT-INPUT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface UISwitch : UIControl @end
@interface LayoutProbe : UIView { @public unsigned layouts; }
@end
@implementation LayoutProbe
- (void)layoutSubviews { layouts++; [self layoutIfNeeded]; }
@end
static unsigned layout_smoke(void) {
    unsigned failures=0;
    UIView *parent=[[UIView alloc] initWithFrame:(CGRect){{0,0},{100,80}}];
    LayoutProbe *child=[[LayoutProbe alloc] initWithFrame:(CGRect){{10,10},{30,20}}];
    [parent addSubview:child];
    failures += ![parent autoresizesSubviews] || [child autoresizingMask]!=0;
    [child setAutoresizingMask:2|8];
    failures += [child autoresizingMask]!=(2|8);
    [parent setFrame:(CGRect){{0,0},{125,95}}];
    CGRect current=[child frame];
    failures += current.origin.x!=10 || current.origin.y!=25 || current.size.width!=55 || current.size.height!=20;
    [parent setAutoresizesSubviews:0];
    [parent setBounds:(CGRect){{0,0},{140,120}}];
    failures += [child frame].size.width!=55 || [child frame].origin.y!=25;
    [child setNeedsLayout]; [child setNeedsLayout];
    [parent layoutIfNeeded]; [parent layoutIfNeeded];
    failures += child->layouts!=1;
    [child setNeedsLayout]; [child layoutIfNeeded];
    failures += child->layouts!=2;
    [child release]; [parent release];
    return failures;
}
static unsigned view_order_smoke(void) {
    unsigned failures=0;
    id pool=[[NSAutoreleasePool alloc] init];
    failures += layout_smoke();
    CGRect frame={{0,0},{40,40}};
    UIView *parent=[[UIView alloc] initWithFrame:frame];
    UIView *other=[[UIView alloc] initWithFrame:frame];
    UIView *a=[[UIView alloc] initWithFrame:frame];
    UIView *b=[[UIView alloc] initWithFrame:frame];
    UIView *c=[[UIView alloc] initWithFrame:frame];
    [parent addSubview:a]; [parent addSubview:b]; [other addSubview:c];
    [parent insertSubview:c aboveSubview:a];
    NSArray *views=[parent subviews],*layers=[[parent layer] sublayers];
    failures += [views count]!=3 || [views objectAtIndex:1]!=c || [[other subviews] count]!=0;
    failures += [c superview]!=parent || [[c layer] superlayer]!=[parent layer];
    failures += [layers count]!=3 || [layers objectAtIndex:1]!=[c layer];
    [parent insertSubview:a aboveSubview:b]; // Move an earlier sibling to the end.
    failures += [[parent subviews] objectAtIndex:2]!=a || [[[parent layer] sublayers] objectAtIndex:2]!=[a layer];
    failures += [parent hitTest:(CGPoint){10,10} withEvent:0]!=a;
    [parent insertSubview:a belowSubview:c];
    [parent insertSubview:c aboveSubview:c]; [parent insertSubview:c belowSubview:c];
    failures += [[parent subviews] objectAtIndex:0]!=a || [[[parent layer] sublayers] objectAtIndex:0]!=[a layer];
    failures += [parent hitTest:(CGPoint){10,10} withEvent:0]!=b;
    [parent exchangeSubviewAtIndex:0 withSubviewAtIndex:2];
    [parent exchangeSubviewAtIndex:1 withSubviewAtIndex:1];
    failures += [[parent subviews] objectAtIndex:0]!=b || [[[parent layer] sublayers] objectAtIndex:0]!=[b layer];
    failures += [[parent subviews] objectAtIndex:2]!=a || [[[parent layer] sublayers] objectAtIndex:2]!=[a layer];
    failures += [parent hitTest:(CGPoint){10,10} withEvent:0]!=a;
    [parent release]; [other release]; [pool release];
    failures += [a retainCount]!=1 || [b retainCount]!=1 || [c retainCount]!=1;
    failures += [a superview]!=0 || [b superview]!=0 || [c superview]!=0;
    [a release]; [b release]; [c release];
    pool=[[NSAutoreleasePool alloc] init];
    CALayer *root=[[CALayer alloc] init],*x=[[CALayer alloc] init],*y=[[CALayer alloc] init];
    failures += !CATransform3DIsIdentity([root transform]) || !CATransform3DIsIdentity(CATransform3DIdentity);
    Transform3D shift=CATransform3DMakeTranslation(2,3,5);
    Transform3D scaled=CATransform3DConcat(shift,CATransform3DMakeScale(3,4,5));
    failures += scaled.m[12]!=6 || scaled.m[13]!=12 || scaled.m[14]!=25 || CATransform3DIsAffine(scaled);
    scaled=CATransform3DScale(shift,3,4,5);
    failures += scaled.m[12]!=2 || scaled.m[13]!=3 || scaled.m[14]!=5 || scaled.m[10]!=5;
    Transform3D turn=CATransform3DRotate(scaled,1.57079633f,2,0,0);
    failures += turn.m[6]<4.999f || turn.m[9]>-3.999f;
    [root setTransform:turn];
    failures += !CATransform3DEqualToTransform([root transform],[[NSValue valueWithCATransform3D:turn] CATransform3DValue]);
    [root setTransform:CATransform3DIdentity];
    failures += !CATransform3DIsAffine([root transform]);
    failures += [root sublayers]!=0;
    [root addSublayer:x]; [root insertSublayer:y above:0];
    failures += [[root sublayers] objectAtIndex:1]!=y;
    [root insertSublayer:y below:0];
    [root insertSublayer:y above:y]; [root insertSublayer:y below:y];
    failures += [[root sublayers] objectAtIndex:0]!=y;
    [root release]; [pool release];
    failures += [x retainCount]!=1 || [y retainCount]!=1 || [x superlayer]!=0 || [y superlayer]!=0;
    [x release]; [y release];
    printf("S5LBOX-HLE-VIEW-ORDER %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned control_lifetime_smoke(void) {
    unsigned failures=0;
    for(unsigned kind=0;kind<3;kind++) {
        id pool=[[NSAutoreleasePool alloc] init];
        Class cls=kind==0?[UIButton class]:(kind==1?[UISwitch class]:[UITextField class]);
        UIView *control=[[cls alloc] initWithFrame:(CGRect){{0,0},{100,40}}];
        NSArray *children=[[control subviews] retain];
        id layer=[[control layer] retain];
        failures += [children count]==0;
        [control release]; [pool release];
        failures += [layer retainCount]!=1;
        for(unsigned i=0;i<[children count];i++) {
            id child=[children objectAtIndex:i];
            failures += [child retainCount]!=1 || [child superview]!=0;
        }
        [children release]; [layer release];
    }
    printf("S5LBOX-HLE-CONTROL-LIFETIME %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface UITouch : NSObject @end
@interface NSTimer : NSObject
+ (id)scheduledTimerWithTimeInterval:(double)interval target:(id)target selector:(SEL)selector userInfo:(id)info repeats:(BOOL)repeats;
- (void)invalidate;
@end
@interface UIAcceleration : NSObject
- (double)x;
- (double)y;
- (double)z;
@end
@interface UIAccelerometer : NSObject
+ (id)sharedAccelerometer;
- (void)setDelegate:(id)delegate;
- (void)setUpdateInterval:(double)interval;
@end
extern void *alcOpenDevice(const char *);
extern void *alcCreateContext(void *,const int *);
extern BOOL alcMakeContextCurrent(void *);
extern void alcDestroyContext(void *);
extern BOOL alcCloseDevice(void *);
extern void alGenBuffers(int,unsigned *);
extern void alDeleteBuffers(int,const unsigned *);
extern void alBufferData(unsigned,int,const void *,int,int);
extern void alGenSources(int,unsigned *);
extern void alDeleteSources(int,const unsigned *);
extern void alSourcei(unsigned,int,int);
extern void alSourcef(unsigned,int,float);
extern void alSourcePlay(unsigned);
extern void alSourceStop(unsigned);
extern void alGetSourcei(unsigned,int,int *);
extern int alGetError(void);
@interface CancelTarget : NSObject { @public unsigned ended,cancelled; }
- (void)ended:(id)sender;
- (void)cancelled:(id)sender;
- (void)worker:(id)sender;
@end
static volatile unsigned workerStarted,workerCancelled;
@implementation CancelTarget
+ (void)load { [super load]; }
- (void)ended:(id)sender { (void)sender; ended++; }
- (void)cancelled:(id)sender { (void)sender; cancelled++; }
- (void)worker:(id)sender {
    (void)sender;
    NSThread *thread=[NSThread currentThread];
    workerStarted=1;
    for (unsigned i=0;i<2000 && ![thread isCancelled];i++)
        [NSThread sleepForTimeInterval:0.001];
    workerCancelled=[thread isCancelled];
}
@end
@interface UIApplication : NSObject
+ (id)sharedApplication;
- (BOOL)canOpenURL:(NSURL *)url;
- (BOOL)openURL:(NSURL *)url;
- (void)setStatusBarHidden:(BOOL)hidden;
- (BOOL)isIdleTimerDisabled;
- (void)setIdleTimerDisabled:(BOOL)disabled;
- (double)statusBarOrientationAnimationDuration;
- (BOOL)isNetworkActivityIndicatorVisible;
- (void)setNetworkActivityIndicatorVisible:(BOOL)visible;
@end
extern int UIApplicationMain(int argc,char **argv,id principal,id delegate);
@interface TransitionProbeDelegate : NSObject {
    UIWindow *_window;
    UIView *_scene,*_child;
    unsigned _completed,_failures;
    BOOL _cancelling;
}
@end
@implementation TransitionProbeDelegate
- (void)applicationDidFinishLaunching:(UIApplication *)app {
    NSURL *unsupported=[NSURL URLWithString:@"fixture:unsupported"];
    _failures += [app canOpenURL:unsupported] || [app openURL:unsupported];
    [app setStatusBarHidden:1];
    _window=[[UIWindow alloc] initWithFrame:(CGRect){{0,0},{320,480}}];
    [_window setBackgroundColor:[UIColor whiteColor]];
    _scene=[[UIView alloc] initWithFrame:(CGRect){{40,80},{240,240}}];
    [_scene setBackgroundColor:[UIColor colorWithRed:1 green:0 blue:0 alpha:1]];
    [_window addSubview:_scene]; [_window makeKeyAndVisible];
    _child=[[UILabel alloc] initWithFrame:(CGRect){{20,30},{200,50}}];
    [(UILabel *)_child setText:@"Outgoing texture"];
    [_scene addSubview:_child];
    [NSTimer scheduledTimerWithTimeInterval:0.2 target:self selector:@selector(next:) userInfo:0 repeats:0];
    [NSTimer scheduledTimerWithTimeInterval:8 target:self selector:@selector(timeout:) userInfo:0 repeats:0];
}
- (void)next:(id)unused {
    (void)unused;
    id kinds[]={@"push",@"moveIn",@"reveal",@"fade"};
    id directions[]={kCATransitionFromRight,kCATransitionFromLeft,kCATransitionFromTop,kCATransitionFromBottom};
    CATransition *animation=[CATransition animation];
    [animation setType:kinds[_completed]]; [animation setSubtype:directions[_completed]];
    [animation setDuration:0.3]; [animation setDelegate:self];
    // Replace and release content before attaching the transition. It must
    // preserve the last rendered tree rather than read the modified model.
    [_child removeFromSuperview]; [_child release];
    _child=[[UILabel alloc] initWithFrame:(CGRect){{20,60},{200,50}}];
    [(UILabel *)_child setText:@"Incoming texture"];
    [_scene addSubview:_child];
    [_scene setBackgroundColor:[UIColor colorWithRed:(_completed&1)?1:0 green:0 blue:(_completed&1)?0:1 alpha:1]];
    [[_scene layer] addAnimation:animation forKey:@"transition"];
    // Mutating the caller's animation must not affect the installed copy.
    [animation setDuration:100];
}
// animationDidStart: is optional and intentionally omitted.
- (void)animationDidStop:(id)animation finished:(BOOL)finished {
    _failures += finished==_cancelling;
    if (!_cancelling) _failures += [(CATransition *)animation duration]!=0.3;
    ++_completed;
    printf("S5LBOX-HLE-TRANSITION CALLBACK %u\n",_completed); fflush(stdout);
    [[_scene layer] removeAnimationForKey:@"transition"];
    if (_completed<4) {
        [self next:0]; // Replacement under the same key must survive cleanup.
    } else if (_completed==4) {
        CATransition *cancel=[CATransition animation];
        [cancel setDuration:10]; [cancel setDelegate:self];
        [[_scene layer] addAnimation:cancel forKey:@"cancel"];
        _cancelling=1;
        [[_scene layer] removeAllAnimations];
    } else {
        [NSTimer scheduledTimerWithTimeInterval:0.3 target:self selector:@selector(done:) userInfo:0 repeats:0];
    }
}
- (void)done:(id)unused {
    (void)unused;
    _failures += _completed!=5;
    printf("S5LBOX-HLE-TRANSITION %s failures=%u\n",_failures?"FAIL":"PASS",_failures); fflush(stdout);
    exit(_failures?1:0);
}
- (void)timeout:(id)unused { (void)unused; puts("S5LBOX-HLE-TRANSITION FAIL timeout"); fflush(stdout); exit(1); }
@end
@interface HLEVisualDelegate : NSObject {
    UIWindow *_window;
    UILabel *_label;
    unsigned _taps;
    UIButton *_audioButton;
    NSTimer *_audioTimer;
    void *_audioDevice,*_audioContext;
    unsigned _audioBuffer,_audioSource;
    BOOL _audioPlaying;
    UIButton *_motionButton;
    unsigned _motionSamples;
    UITextField *_textField;
    unsigned _edits;
    UIButton *_idleButton;
}
@end
@implementation HLEVisualDelegate
- (void)applicationDidFinishLaunching:(UIApplication *)application {
    [application setStatusBarHidden:1];
    char path[1024]; snprintf(path,sizeof path,"%s/Documents/visual-touch.txt",getenv("HOME"));
    FILE *saved=fopen(path,"r");
    if (saved) { if (fscanf(saved,"%u",&_taps)!=1) _taps=0; fclose(saved); }
    _window=[[UIWindow alloc] initWithFrame:(CGRect){{0,0},{320,480}}];
    [_window setBackgroundColor:[UIColor colorWithRed:0.06f green:0.12f blue:0.25f alpha:1]];
    _label=[[UILabel alloc] initWithFrame:(CGRect){{12,130},{296,60}}];
    [_label setBackgroundColor:[UIColor colorWithRed:0 green:0 blue:0 alpha:0]];
    char title[96]; snprintf(title,sizeof title,"Saved touches: %u",_taps);
    [_label setText:[NSString stringWithUTF8String:title]];
    [_label setTextColor:[UIColor whiteColor]];
    [_label setTextAlignment:1];
    [_window addSubview:_label];
    _textField=[[UITextField alloc] initWithFrame:(CGRect){{30,60},{260,44}}];
    [_textField setDelegate:self];
    char textPath[1024],savedText[1024]={0};
    snprintf(textPath,sizeof textPath,"%s/Documents/visual-keyboard.txt",getenv("HOME"));
    FILE *textFile=fopen(textPath,"r");
    if (textFile) { fread(savedText,1,sizeof savedText-1,textFile); fclose(textFile); }
    [_textField setText:[NSString stringWithUTF8String:savedText]];
    [_textField addTarget:self action:@selector(textChanged:) forControlEvents:(1u<<17)];
    [_window addSubview:_textField];
    _idleButton=[UIButton buttonWithType:1];
    [_idleButton setFrame:(CGRect){{50,195},{220,35}}];
    [_idleButton setTitle:@"Keep awake: Off" forState:0];
    [_idleButton addTarget:self action:@selector(idleTapped:) forControlEvents:64];
    [_window addSubview:_idleButton];
    UIButton *button=[UIButton buttonWithType:1];
    [button setFrame:(CGRect){{50,245},{220,64}}];
    [button setTitle:@"Test guest touch" forState:0];
    [button addTarget:self action:@selector(tapped:) forControlEvents:64];
    [_window addSubview:button];
    _audioButton=[UIButton buttonWithType:1];
    [_audioButton setFrame:(CGRect){{50,335},{220,64}}];
    [_audioButton setTitle:@"Play audio" forState:0];
    [_audioButton addTarget:self action:@selector(audioTapped:) forControlEvents:64];
    [_window addSubview:_audioButton];
    _motionButton=[UIButton buttonWithType:1];
    [_motionButton setFrame:(CGRect){{30,415},{260,44}}];
    [_motionButton setTitle:@"Read motion" forState:0];
    [_motionButton addTarget:self action:@selector(motionTapped:) forControlEvents:64];
    [_window addSubview:_motionButton];
    [_window makeKeyAndVisible];
    puts("S5LBOX-HLE-VISUAL READY"); fflush(stdout);
    printf("S5LBOX-HLE-VISUAL RESTORED touches=%u exits=%d\n",_taps,
        [[NSUserDefaults standardUserDefaults] integerForKey:@"CompletedExits"]); fflush(stdout);
}
- (void)saveText {
    char path[1024]; snprintf(path,sizeof path,"%s/Documents/visual-keyboard.txt",getenv("HOME"));
    FILE *file=fopen(path,"w");
    if (file) { fputs([[_textField text] UTF8String],file); fclose(file); }
}
- (void)textChanged:(id)sender {
    (void)sender;
    char title[96]; snprintf(title,sizeof title,"Keyboard edits: %u",++_edits);
    [_label setText:[NSString stringWithUTF8String:title]];
}
- (BOOL)textField:(UITextField *)field shouldChangeCharactersInRange:(NSRange)range replacementString:(NSString *)text {
    (void)field; (void)range;
    // A deliberate delegate rejection for the keyboard regression test.
    return ![text isEqualToString:@"!"];
}
- (BOOL)textFieldShouldReturn:(UITextField *)field {
    [self saveText];
    return [field resignFirstResponder];
}
- (void)motionTapped:(id)sender {
    (void)sender;
    UIAccelerometer *motion=[UIAccelerometer sharedAccelerometer];
    [motion setUpdateInterval:0.25]; [motion setDelegate:self];
}
- (void)idleTapped:(id)sender {
    (void)sender;
    UIApplication *application=[UIApplication sharedApplication];
    BOOL disabled=![application isIdleTimerDisabled];
    [application setIdleTimerDisabled:disabled];
    [_idleButton setTitle:disabled?@"Keep awake: On":@"Keep awake: Off" forState:0];
}
- (void)accelerometer:(UIAccelerometer *)sensor didAccelerate:(UIAcceleration *)sample {
    (void)sensor;
    char title[96]; snprintf(title,sizeof title,"Tilt %.2f  %.2f  %.2f",[sample x],[sample y],[sample z]);
    [_motionButton setTitle:[NSString stringWithUTF8String:title] forState:0];
    if (++_motionSamples==4) { puts("S5LBOX-HLE-VISUAL MOTION samples=4"); fflush(stdout); }
}
- (void)tapped:(id)sender {
    (void)sender;
    char text[96]; snprintf(text,sizeof text,"Guest touches: %u",++_taps);
    [_label setText:[NSString stringWithUTF8String:text]];
    [_window setBackgroundColor:[UIColor colorWithRed:0.05f green:0.32f blue:0.22f alpha:1]];
    char path[1024]; snprintf(path,sizeof path,"%s/Documents/visual-touch.txt",getenv("HOME"));
    FILE *file=fopen(path,"w");
    if (file) { fprintf(file,"%u\n",_taps); fclose(file); }
    printf("S5LBOX-HLE-VISUAL TOUCH count=%u saved=%d\n",_taps,file!=NULL); fflush(stdout);
}
- (void)audioTick:(id)timer {
    (void)timer;
    if (!_audioPlaying) return;
    alcMakeContextCurrent(_audioContext);
    int position=0; alGetSourcei(_audioSource,0x1025,&position); // AL_SAMPLE_OFFSET
    char title[64]; snprintf(title,sizeof title,"Audio: %d",position);
    [_audioButton setTitle:[NSString stringWithUTF8String:title] forState:0];
}
- (void)audioTapped:(id)sender {
    (void)sender;
    if (!_audioContext) {
        if (!_audioDevice) _audioDevice=alcOpenDevice(NULL);
        if (_audioDevice) _audioContext=alcCreateContext(_audioDevice,NULL);
        if (!_audioContext || !alcMakeContextCurrent(_audioContext)) {
            if (_audioContext) { alcDestroyContext(_audioContext); _audioContext=NULL; }
            [_audioButton setTitle:@"Audio unavailable" forState:0]; return;
        }
        short samples[44100];
        for (unsigned i=0;i<44100;i++) samples[i]=(short)(((int)(i%100)-50)*200);
        alGenBuffers(1,&_audioBuffer);
        alBufferData(_audioBuffer,0x1101,samples,sizeof samples,44100); // MONO16
        alGenSources(1,&_audioSource);
        alSourcei(_audioSource,0x1009,(int)_audioBuffer); // AL_BUFFER
        alSourcei(_audioSource,0x1007,1); // AL_LOOPING
        alSourcef(_audioSource,0x100a,0.1f); // Quiet fixture; never changes host volume.
        _audioTimer=[NSTimer scheduledTimerWithTimeInterval:0.25 target:self
            selector:@selector(audioTick:) userInfo:0 repeats:1];
    }
    alcMakeContextCurrent(_audioContext);
    _audioPlaying=!_audioPlaying;
    if (_audioPlaying) alSourcePlay(_audioSource);
    else { alSourceStop(_audioSource); [_audioButton setTitle:@"Play audio" forState:0]; }
    int error=alGetError();
    if (error) { _audioPlaying=0; [_audioButton setTitle:@"Audio error" forState:0]; }
    printf("S5LBOX-HLE-VISUAL AUDIO playing=%d error=%d\n",_audioPlaying,error); fflush(stdout);
}
- (void)applicationWillResignActive:(UIApplication *)application {
    (void)application;
    puts("S5LBOX-HLE-VISUAL INTERRUPTED"); fflush(stdout);
}
- (void)applicationWillTerminate:(UIApplication *)application {
    (void)application;
    [self saveText];
    NSUserDefaults *defaults=[NSUserDefaults standardUserDefaults];
    int exits=[defaults integerForKey:@"CompletedExits"]+1;
    // Intentionally do not call synchronize: the runtime must flush changes
    // made by termination callbacks, not only changes made before Home.
    [defaults setInteger:exits forKey:@"CompletedExits"];
    [_audioTimer invalidate];
    [[UIAccelerometer sharedAccelerometer] setDelegate:0];
    if (_audioContext) {
        alcMakeContextCurrent(_audioContext);
        if (_audioSource) alDeleteSources(1,&_audioSource);
        if (_audioBuffer) alDeleteBuffers(1,&_audioBuffer);
        alcMakeContextCurrent(NULL); alcDestroyContext(_audioContext);
    }
    if (_audioDevice) alcCloseDevice(_audioDevice);
    printf("S5LBOX-HLE-VISUAL TERMINATING exits=%d\n",exits); fflush(stdout);
}
@end
@interface KVCFixture : NSObject {
@public int _count; signed char _tiny; long long _wide; unsigned long _unsigned;
    double _real; CGPoint _point; id _object;
    unsigned char _byte; short _short; unsigned short _ushort;
    unsigned long long _uwide; float _fraction; unsigned _nilCalls, _undefinedCalls;
}
- (int)getPriority;
- (int)priority;
- (float)fraction;
@end
@implementation KVCFixture
- (int)getPriority { return 3; }
- (int)priority { return 99; }
- (float)fraction { return _fraction; }
- (void)setPriority:(int)value { _count=value+1; }
- (void)_setPriority:(int)value { _count=value+100; }
- (void)setFraction:(float)value { _fraction=value; }
- (void)setReal:(double)value { _real=value; }
- (void)_setPoint:(CGPoint)value { _point=value; }
- (id)valueForUndefinedKey:(id)key { (void)key; return @"missing"; }
- (void)setValue:(id)value forUndefinedKey:(id)key { (void)value; (void)key; _undefinedCalls++; }
- (void)setNilValueForKey:(id)key { (void)key; _nilCalls++; }
@end
@interface KVCChild : KVCFixture @end
@implementation KVCChild @end
@interface KVCNoDirect : KVCFixture @end
@implementation KVCNoDirect
+ (BOOL)accessInstanceVariablesDirectly { return 0; }
@end
static unsigned kvc_smoke(void) {
    KVCFixture *object=[[KVCChild alloc] init];
    object->_count=-42; object->_tiny=-7; object->_wide=-9000000000LL;
    object->_unsigned=0xfedcba98UL; object->_real=3.125; object->_point=(CGPoint){1,2};
    object->_fraction=1.5f;
    object->_object=@"key";
    unsigned failures=[[object valueForKey:@"priority"] longValue]!=3;
    NSDictionary *dictionary=[NSDictionary dictionaryWithObject:@"value" forKey:@"key"];
    failures += [dictionary valueForKey:0]!=0 || [[NSDictionary dictionary] valueForKey:0]!=0;
    failures += [dictionary valueForKey:@"missing"]!=0 || ![[dictionary valueForKey:@"key"] isEqualToString:@"value"];
    id mutableDictionary=[dictionary mutableCopy];
    failures += [mutableDictionary valueForKey:0]!=0 || ![[mutableDictionary valueForKey:@"key"] isEqualToString:@"value"];
    [mutableDictionary release];
    failures += [[object valueForKey:@"count"] longValue]!=-42;
    failures += [[object valueForKey:@"tiny"] longValue]!=-7;
    failures += [[object valueForKey:@"wide"] longLongValue]!=-9000000000LL;
    failures += [[object valueForKey:@"unsigned"] unsignedLongValue]!=0xfedcba98UL;
    failures += [[object valueForKey:@"real"] doubleValue]!=3.125;
    failures += [[object valueForKey:@"fraction"] doubleValue]!=1.5;
    CGPoint point=[[object valueForKey:@"point"] CGPointValue];
    failures += point.x!=1 || point.y!=2;
    failures += [object valueForKey:@"object"]!=object->_object;
    failures += [[object valueForKeyPath:@"object.length"] longValue]!=3;
    failures += [[object valueForKey:@"absent"] isEqualToString:@"missing"]==0;
    failures += [[object valueForKey:@""] isEqualToString:@"missing"]==0;
    failures += [[[NSNumber numberWithDouble:4.5] valueForKey:@"doubleValue"] doubleValue]!=4.5;
    object->_object=0;
    failures += [object valueForKeyPath:@"object.length"]!=0;
    [object setValue:[NSNumber numberWithInt:41] forKey:@"priority"];
    failures += object->_count!=42;
    [object setValue:[NSNumber numberWithInt:-56] forKey:@"count"];
    [object setValue:[NSNumber numberWithInt:-12] forKey:@"tiny"];
    [object setValue:[NSNumber numberWithInt:255] forKey:@"byte"];
    [object setValue:[NSNumber numberWithInt:-1234] forKey:@"short"];
    [object setValue:[NSNumber numberWithInt:65535] forKey:@"ushort"];
    [object setValue:[NSNumber numberWithLongLong:-123456789012LL] forKey:@"wide"];
    [object setValue:[NSNumber numberWithUnsignedLongLong:0xfedcba9876543210ULL] forKey:@"uwide"];
    [object setValue:[NSNumber numberWithUnsignedLong:0xffffffffUL] forKey:@"unsigned"];
    [object setValue:[NSNumber numberWithDouble:2.25] forKey:@"fraction"];
    [object setValue:[NSNumber numberWithDouble:-6.125] forKey:@"real"];
    [object setValue:[NSValue valueWithCGPoint:(CGPoint){7,8}] forKey:@"point"];
    failures += object->_count!=-56 || object->_tiny!=-12 || object->_byte!=255;
    failures += object->_short!=-1234 || object->_ushort!=65535;
    failures += object->_wide!=-123456789012LL || object->_uwide!=0xfedcba9876543210ULL;
    failures += object->_unsigned!=0xffffffffUL || object->_fraction!=2.25 || object->_real!=-6.125;
    failures += object->_point.x!=7 || object->_point.y!=8;
    [object setValue:0 forKey:@"count"];
    [object setValue:0 forKey:@"real"];
    failures += object->_nilCalls!=2 || object->_count!=-56 || object->_real!=-6.125;
    [object setValue:0 forKey:@""];
    [object setValue:0 forKey:@"absent"];
    failures += object->_undefinedCalls!=2;
    KVCFixture *child=[[KVCFixture alloc] init];
    [object setValue:child forKey:@"object"];
    failures += [child retainCount]!=2;
    [object setValue:child forKey:@"object"];
    failures += [child retainCount]!=2;
    [object setValue:[NSNumber numberWithInt:123] forKeyPath:@"object.count"];
    failures += child->_count!=123;
    [object setValue:[NSNumber numberWithInt:124] forKeyPath:@"count"];
    failures += object->_count!=124;
    [object setValue:0 forKey:@"object"];
    failures += [child retainCount]!=1 || object->_object!=0;
    [object setValue:0 forKeyPath:@"object.count"];
    [child release];
    [object release];
    KVCNoDirect *disabled=[[KVCNoDirect alloc] init];
    failures += [[disabled valueForKey:@"count"] isEqualToString:@"missing"]==0;
    [disabled setValue:[NSNumber numberWithInt:12] forKey:@"count"];
    failures += disabled->_count!=0 || disabled->_undefinedCalls!=1;
    [disabled release];
    NSScanner *scanner=[NSScanner scannerWithString:@"01234"];
    [scanner setValue:[NSNumber numberWithInt:3] forKey:@"scanLocation"];
    failures += [scanner scanLocation]!=3;
    [scanner setValue:0 forKey:@"charactersToBeSkipped"];
    failures += [scanner valueForKey:@"charactersToBeSkipped"]!=0;
    return failures;
}
static unsigned sort_smoke(void) {
    unsigned failures=0;
    id member=[[NSObject alloc] init];
    id pool=[[NSAutoreleasePool alloc] init];
    NSSet *sourceSet=[NSSet setWithObject:member];
    NSMutableSet *derived=[NSMutableSet setWithSet:sourceSet];
    NSSet *fixed=[derived copy];
    NSMutableSet *modifiable=[fixed mutableCopy];
    NSArray *members=[[derived allObjects] retain];
    [derived addObject:member];
    [derived addObject:@"extra"];
    [derived minusSet:sourceSet];
    failures += [derived count]!=1 || [derived containsObject:member] || ![derived containsObject:@"extra"];
    [derived intersectSet:sourceSet];
    failures += [derived count]!=0;
    [modifiable minusSet:modifiable];
    failures += [modifiable count]!=0;
    NSCountedSet *counts=[NSCountedSet setWithObjects:member,member,@"other",0];
    NSCountedSet *duplicate=[counts copy];
    [counts removeObject:member];
    failures += [counts count]!=2 || [counts countForObject:member]!=1 || [counts member:member]!=member;
    failures += [duplicate countForObject:member]!=2 || [duplicate countForObject:@"other"]!=1;
    [counts removeObject:member]; [counts removeObject:member];
    failures += [counts count]!=1 || [counts countForObject:member]!=0 || [counts containsObject:member];
    [counts removeAllObjects]; [counts addObject:member]; [counts addObject:member];
    failures += [counts count]!=1 || [counts countForObject:member]!=2;
    [duplicate release];
    [derived removeAllObjects]; [modifiable removeAllObjects];
    failures += [derived count]!=0 || [modifiable count]!=0 || ![fixed containsObject:member];
    failures += [sourceSet count]!=1 || [members count]!=1 || [members objectAtIndex:0]!=member;
    [modifiable release]; [fixed release]; [pool release];
    failures += [member retainCount]!=2;
    [members release];
    failures += [member retainCount]!=1;
    id classKey=(id)[NSObject class];
    NSDictionary *byClass=[NSDictionary dictionaryWithObject:@"entry" forKey:classKey];
    failures += ![[byClass objectForKey:classKey] isEqualToString:@"entry"];
    [member release];
    NSMutableDictionary *values=[[NSMutableDictionary alloc] init];
    [values setValuesForKeysWithDictionary:[NSDictionary dictionaryWithObject:@"keep" forKey:@"first"]];
    [values setValuesForKeysWithDictionary:[NSDictionary dictionaryWithObjectsAndKeys:
        [NSNull null],@"first",@"new",@"second",0]];
    failures += [values objectForKey:@"first"]!=0 || ![[values objectForKey:@"second"] isEqualToString:@"new"];
    [values setValuesForKeysWithDictionary:[NSDictionary dictionaryWithObject:@"last" forKey:@"third"]];
    id result=@"unchanged";
    failures+=CFDictionaryGetValueIfPresent(values,@"first",&result) || ![result isEqualToString:@"unchanged"];
    failures+=!CFDictionaryGetValueIfPresent(values,@"second",&result) || ![result isEqualToString:@"new"];
    failures+=!CFDictionaryGetValueIfPresent(values,@"second",0) || !CFDictionaryContainsKey(values,@"third");
    DictionaryVisits visits={values,0,0};
    CFDictionaryApplyFunction([NSDictionary dictionary],visitPair,&visits);
    failures += visits.count!=0;
    CFDictionaryApplyFunction(values,visitPair,&visits);
    failures += visits.count!=2 || visits.errors!=0;
    [values release];
    // Non-zero capacity and separate raw/retaining key and value policies.
    id value=[[NSObject alloc] init], raw=(id)0x100;
    id dict=CFDictionaryCreateMutable(0,2,0,kCFTypeDictionaryValueCallBacks);
    CFDictionaryAddValue(dict,raw,value);
    CFDictionaryAddValue(dict,raw,@"ignored");
    failures += [dict count]!=1 || [value retainCount]!=2;
    failures += !CFDictionaryGetValueIfPresent(dict,raw,&result) || result!=value;
    CFDictionarySetValue(dict,raw,@"replaced");
    failures += [value retainCount]!=1;
    CFDictionarySetValue(dict,(id)0x200,value);
    CFRelease(dict);
    failures += [value retainCount]!=1;
    id keys[]={value,value}, entries[]={raw,(id)0x200};
    dict=CFDictionaryCreate(0,keys,entries,2,kCFTypeDictionaryKeyCallBacks,0);
    failures += [dict count]!=1 || [value retainCount]!=2;
    failures += !CFDictionaryGetValueIfPresent(dict,value,&result) || result!=raw;
    CFRelease(dict);
    failures += [value retainCount]!=1;
    [value release];
    dict=CFDictionaryCreate(0,0,0,0,0,0);
    failures += !dict || [dict count]!=0;
    CFRelease(dict);
    failures += CFDictionaryCreateMutable(0,-1,0,0)!=0 || CFDictionaryCreate(0,0,0,2,0,0)!=0;
    id objects[]={@"a",@"b"};
    NSMutableArray *single=[NSMutableArray arrayWithObject:objects[0]];
    NSMutableArray *pair=[NSMutableArray arrayWithObjects:objects count:2];
    [pair exchangeObjectAtIndex:0 withObjectAtIndex:1];
    [pair exchangeObjectAtIndex:1 withObjectAtIndex:1];
    failures += [pair objectAtIndex:0]!=objects[1] || [pair objectAtIndex:1]!=objects[0];
    failures += [single count]!=1 || [pair count]!=2 || [[NSMutableArray arrayWithObjects:0] count]!=0;
    NSMutableArray *sequence=[NSMutableArray arrayWithObjects:@"a",@"b",@"b",@"c",@"b",@"a",0];
    NSArray *slice=[sequence subarrayWithRange:(NSRange){1,3}];
    failures += [slice count]!=3 || ![[slice objectAtIndex:2] isEqualToString:@"c"];
    [sequence removeObjectsInRange:(NSRange){6,0}];
    [sequence removeObjectsInRange:(NSRange){2,2}];
    failures += [sequence count]!=4 || [sequence indexOfObjectIdenticalTo:@"b"]!=1;
    [sequence removeObject:@"b"];
    failures += [sequence count]!=2 || ![[sequence objectAtIndex:1] isEqualToString:@"a"];
    [sequence removeObjectIdenticalTo:@"a"];
    failures += [sequence count]!=0;
    [sequence removeLastObject];
    [single removeAllObjects]; [pair removeObjectsInArray:pair];
    failures += [single count]!=0 || [pair count]!=0;
    NSMutableString *key=[@"score" mutableCopy];
    NSSortDescriptor *score=[[NSSortDescriptor alloc] initWithKey:key ascending:1];
    [key setString:@"changed"]; [key release];
    failures += ![[score key] isEqualToString:@"score"] || ![score ascending] || [score selector]!=@selector(compare:);
    id low=[NSDictionary dictionaryWithObject:[NSNumber numberWithInt:1] forKey:@"score"];
    id high=[NSDictionary dictionaryWithObject:[NSNumber numberWithInt:3] forKey:@"score"];
    id tie=[NSDictionary dictionaryWithObject:[NSNumber numberWithInt:1] forKey:@"score"];
    id missing=[NSDictionary dictionary];
    failures += [score compareObject:low toObject:high]>=0 || [score compareObject:high toObject:low]<=0;
    failures += [score compareObject:low toObject:tie]!=0;
    failures += [score compareObject:missing toObject:low]>=0 || [score compareObject:low toObject:missing]<=0;
    NSSortDescriptor *reverse=[score reversedSortDescriptor];
    failures += [reverse ascending] || ![[reverse key] isEqualToString:@"score"];
    failures += [reverse compareObject:low toObject:high]<=0;
    id copied=[score copy]; failures += copied!=score; [copied release];
    NSArray *source=[NSArray arrayWithObjects:high,low,tie,missing,0];
    NSArray *sorted=[source sortedArrayUsingDescriptors:[NSArray arrayWithObjects:score,0]];
    failures += [source objectAtIndex:0]!=high || [sorted count]!=4;
    failures += [sorted objectAtIndex:0]!=missing || [sorted objectAtIndex:1]!=low || [sorted objectAtIndex:2]!=tie || [sorted objectAtIndex:3]!=high;
    NSMutableArray *mutable=[source mutableCopy];
    [mutable sortUsingDescriptors:[NSArray arrayWithObjects:reverse,0]];
    failures += [mutable objectAtIndex:0]!=high || [mutable objectAtIndex:3]!=missing;
    [mutable sortUsingDescriptors:[NSArray array]];
    failures += [mutable objectAtIndex:0]!=high || [mutable count]!=4;
    [mutable release];
    id nestedLow=[NSDictionary dictionaryWithObject:low forKey:@"entry"];
    id nestedHigh=[NSDictionary dictionaryWithObject:high forKey:@"entry"];
    NSSortDescriptor *nested=[NSSortDescriptor sortDescriptorWithKey:@"entry.score" ascending:1];
    failures += [nested compareObject:nestedLow toObject:nestedHigh]>=0;
    NSSortDescriptor *text=[NSSortDescriptor sortDescriptorWithKey:0 ascending:1 selector:@selector(caseInsensitiveCompare:)];
    failures += [text key]!=0 || [text selector]!=@selector(caseInsensitiveCompare:);
    failures += [text compareObject:@"a" toObject:@"B"]>=0 || [text compareObject:@"A" toObject:@"a"]!=0;
    // A second descriptor must resolve equal primary values.
    id byLength=[NSSortDescriptor sortDescriptorWithKey:@"length" ascending:1];
    NSArray *strings=[NSArray arrayWithObjects:@"bb",@"a",@"AA",0];
    mutable=[strings mutableCopy];
    sorted=[mutable sortedArrayUsingSelector:@selector(caseInsensitiveCompare:)];
    failures += ![[sorted objectAtIndex:0] isEqualToString:@"a"] || ![[sorted objectAtIndex:1] isEqualToString:@"AA"];
    failures += ![[mutable objectAtIndex:0] isEqualToString:@"bb"];
    [mutable release];
    sorted=[strings sortedArrayUsingDescriptors:[NSArray arrayWithObjects:byLength,text,0]];
    failures += ![[sorted objectAtIndex:0] isEqualToString:@"a"] || ![[sorted objectAtIndex:1] isEqualToString:@"AA"];
    [score release];
    printf("S5LBOX-HLE-SORT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
extern id const kCFBundleIdentifierKey, NSBundleDidLoadNotification, NSLoadedClasses;
extern id const UIApplicationWillChangeStatusBarOrientationNotification;
extern const double kCLLocationAccuracyHundredMeters;
static unsigned geometry_dictionary_smoke(void) {
    unsigned failures=0;
    NSAutoreleasePool *pool=[[NSAutoreleasePool alloc] init];
    failures += ![kCFBundleIdentifierKey isEqualToString:@"CFBundleIdentifier"];
    failures += ![NSBundleDidLoadNotification isEqualToString:@"NSBundleDidLoadNotification"];
    failures += ![NSLoadedClasses isEqualToString:@"NSLoadedClasses"];
    failures += !UIApplicationWillChangeStatusBarOrientationNotification;
    failures += kCLLocationAccuracyHundredMeters!=100.0;
    NSEnumerator *keys=[[NSDictionary dictionaryWithObject:@"v" forKey:@"k"] keyEnumerator];
    failures += ![[keys nextObject] isEqualToString:@"k"] || [keys nextObject]!=0;
    NSDictionary *empty=[NSDictionary dictionaryWithDictionary:0];
    NSMutableDictionary *copy=[[NSMutableDictionary alloc] initWithDictionary:0];
    failures += !empty || !copy || [empty count]!=0 || [copy count]!=0;
    [copy release];
    id point=CGPointCreateDictionaryRepresentation((CGPoint){1.25f,-2.5f});
    id size=CGSizeCreateDictionaryRepresentation((CGSize){3.5f,-4.25f});
    id rect=CGRectCreateDictionaryRepresentation((CGRect){{-12.5f,6.25f},{-3,4}});
    [pool release];
    failures += [point retainCount]!=1 || [size retainCount]!=1 || [rect retainCount]!=1;
    failures += CFGetTypeID(point)!=CFDictionaryGetTypeID();
    failures += CFGetTypeID([point objectForKey:@"X"])!=CFNumberGetTypeID();
    failures += [[point objectForKey:@"X"] doubleValue]!=1.25 || [[point objectForKey:@"Y"] doubleValue]!=-2.5;
    failures += [[size objectForKey:@"Width"] doubleValue]!=3.5 || [[size objectForKey:@"Height"] doubleValue]!=-4.25;
    CGRect input={{3,5},{16,18}}, slice, rest;
    CGRectDivide(input,&slice,&rest,4,0);
    failures += slice.origin.x!=3 || slice.size.width!=4 || rest.origin.x!=7 || rest.size.width!=12;
    CGRectDivide(input,&slice,&rest,4,1);
    failures += slice.origin.y!=5 || slice.size.height!=4 || rest.origin.y!=9 || rest.size.height!=14;
    CGRectDivide(input,&slice,&rest,4,2);
    failures += slice.origin.x!=15 || slice.size.width!=4 || rest.size.width!=12;
    CGRectDivide(input,&slice,&rest,24,3);
    failures += slice.origin.y!=5 || slice.size.height!=18 || rest.size.height!=0;
    CGPoint p={0,0}; CGSize s={0,0}; CGRect r={{0,0},{0,0}};
    failures += !CGPointMakeWithDictionaryRepresentation(point,&p) || p.x!=1.25f || p.y!=-2.5f;
    failures += !CGSizeMakeWithDictionaryRepresentation(size,&s) || s.width!=3.5f || s.height!=-4.25f;
    failures += !CGRectMakeWithDictionaryRepresentation(rect,&r) || r.origin.x!=-12.5f || r.origin.y!=6.25f || r.size.width!=-3 || r.size.height!=4;
    // Saved geometry must remain usable after an archive round trip.
    id data=[NSKeyedArchiver archivedDataWithRootObject:rect];
    id decoded=[NSKeyedUnarchiver unarchiveObjectWithData:data];
    failures += !CGRectMakeWithDictionaryRepresentation(decoded,&r) || r.origin.x!=-12.5f || r.size.width!=-3;
    p=(CGPoint){77,88};
    failures += CGPointMakeWithDictionaryRepresentation([NSDictionary dictionary],&p) || p.x!=77 || p.y!=88;
    id onlyX=[NSDictionary dictionaryWithObject:[NSNumber numberWithInt:5] forKey:@"X"];
    failures += CGPointMakeWithDictionaryRepresentation(onlyX,&p) || p.x!=5 || p.y!=88;
    p=(CGPoint){77,88};
    id onlyY=[NSDictionary dictionaryWithObject:[NSNumber numberWithInt:5] forKey:@"Y"];
    failures += CGPointMakeWithDictionaryRepresentation(onlyY,&p) || p.x!=77 || p.y!=88;
    id mixed=[NSDictionary dictionaryWithObjectsAndKeys:kCFBooleanTrue,@"X",
        [NSNumber numberWithInt:-4],@"Y",@"ignored",@"extra",0];
    failures += !CGPointMakeWithDictionaryRepresentation(mixed,&p) || p.x!=1 || p.y!=-4;
    [point release]; [size release]; [rect release];
    printf("S5LBOX-HLE-GEOMETRY-DICTIONARY %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

static unsigned scanner_numeric_smoke(void) {
    unsigned failures=0;
    struct { id text; double value; unsigned end; } cases[]={
        {@"  -12.5e+2x",-1250,10}, {@".5rest",0.5,2}, {@"1.e2!",100,4},
        {@"1e+",1,1}, {@"+1.25",1.25,5}, {@"0x1.8p+1",0,1}, {@"1,5",1,1},
        {@"\u0661\u0662.\u0665x",12.5,4}, {@"\uff11\uff12e\uff12!",1200,4}
    };
    for(unsigned i=0;i<sizeof(cases)/sizeof(*cases);i++) {
        NSScanner *scanner=[NSScanner scannerWithString:cases[i].text];
        float f=37; double d=37;
        failures += ![scanner scanFloat:&f] || f!=(float)cases[i].value || [scanner scanLocation]!=cases[i].end;
        [scanner setScanLocation:0];
        failures += ![scanner scanDouble:&d] || d!=cases[i].value || [scanner scanLocation]!=cases[i].end;
    }
    id invalid[]={@"",@" ",@"  nope",@"  +",@".",@"nan",@"inf",@"  .e2",@"--1",@"\U0001d7d9\U0001d7da"};
    for(unsigned i=0;i<sizeof(invalid)/sizeof(*invalid);i++) {
        NSScanner *scanner=[NSScanner scannerWithString:invalid[i]];
        float f=37; double d=37;
        failures += [scanner scanFloat:&f] || f!=37 || [scanner scanLocation]!=0;
        failures += [scanner scanDouble:&d] || d!=37 || [scanner scanLocation]!=0;
    }
    NSScanner *scanner=[NSScanner scannerWithString:@"\U0001f34e\u00a0.75x"];
    [scanner setScanLocation:2]; double d=37;
    failures += ![scanner scanDouble:&d] || d!=0.75 || [scanner scanLocation]!=6;
    scanner=[NSScanner scannerWithString:@" 1.5"];
    [scanner setCharactersToBeSkipped:0];
    failures += [scanner scanDouble:&d] || d!=0.75 || [scanner scanLocation]!=0;
    scanner=[NSScanner scannerWithString:@"1.5"];
    failures += ![scanner scanFloat:NULL] || [scanner scanLocation]!=3;
    failures += [scanner scanDouble:NULL] || [scanner scanLocation]!=3;
    scanner=[NSScanner scannerWithString:@"-0"];
    float f=37; unsigned bits=0;
    failures += ![scanner scanFloat:&f]; memcpy(&bits,&f,4); failures += bits!=0x80000000U;
    scanner=[NSScanner scannerWithString:@"1e100"];
    failures += ![scanner scanFloat:&f] || !__builtin_isinf(f) || [scanner scanLocation]!=5;
    scanner=[NSScanner scannerWithString:@"1e-100"];
    failures += ![scanner scanFloat:&f] || f!=0 || [scanner scanLocation]!=6;
    scanner=[NSScanner scannerWithString:@"-1e9999"];
    failures += ![scanner scanDouble:&d] || !__builtin_isinf(d) || d>=0 || [scanner scanLocation]!=7;
    scanner=[NSScanner scannerWithString:@"1e-9999"];
    failures += ![scanner scanDouble:&d] || d!=0 || [scanner scanLocation]!=7;
    printf("S5LBOX-HLE-SCANNER-NUMERIC %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

static unsigned scanner_string_smoke(void) {
    unsigned failures=0;
    const char *extensions="GL_one GL_another GL_ONE";
    char *(*volatile find)(const char *,const char *)=strcasestr;
    failures += find(extensions,"gl_ONE")!=extensions;
    failures += find(extensions,"aNoThEr")!=extensions+10;
    failures += find(extensions,"")!=extensions || find(extensions,"ONE!")!=NULL;
    id sentinel=@"unchanged",part=sentinel;
    NSScanner *scanner=[NSScanner scannerWithString:@""];
    failures += [scanner scanUpToString:@";" intoString:&part] || part!=sentinel;
    failures += [scanner scanString:@";" intoString:&part] || part!=sentinel;
    failures += [scanner scanString:@"" intoString:&part] || part!=sentinel;
    scanner=[NSScanner scannerWithString:@"   \n"];
    failures += [scanner scanUpToString:@";" intoString:&part] || part!=sentinel;
    scanner=[NSScanner scannerWithString:@";tail"];
    failures += [scanner scanUpToString:@";" intoString:&part] || part!=sentinel || [scanner scanLocation]!=0;
    failures += [scanner scanString:@"other" intoString:&part] || part!=sentinel || [scanner scanLocation]!=0;
    failures += [scanner scanString:@"" intoString:&part] || part!=sentinel || [scanner scanLocation]!=0;
    failures += ![scanner scanString:@";" intoString:NULL] || [scanner scanLocation]!=1;
    failures += ![scanner scanUpToString:@";" intoString:&part] || ![part isEqualToString:@"tail"] || [scanner scanLocation]!=5;
    part=sentinel;
    failures += [scanner scanUpToString:@";" intoString:&part] || part!=sentinel || [scanner scanLocation]!=5;

    // A common replacement loop must terminate after the last unmatched suffix.
    // Bound the fixture so a regression reports failure rather than exhausting memory.
    scanner=[NSScanner scannerWithString:@"one&amp;two&amp;tail"];
    NSMutableString *joined=[NSMutableString stringWithString:@""];
    unsigned count=0;
    while (count<8 && [scanner scanUpToString:@"&amp;" intoString:&part]) {
        [joined appendString:part];
        if ([scanner scanString:@"&amp;" intoString:NULL]) [joined appendString:@"&"];
        count++;
    }
    failures += count!=3 || ![joined isEqualToString:@"one&two&tail"] || [scanner scanLocation]!=20;

    scanner=[NSScanner scannerWithString:@" \U0001F34E;end"];
    [scanner setCharactersToBeSkipped:0];
    failures += ![scanner scanUpToString:@";" intoString:&part] || ![part isEqualToString:@" \U0001F34E"] || [scanner scanLocation]!=3;
    failures += ![scanner scanString:@";" intoString:&part] || ![part isEqualToString:@";"] || [scanner scanLocation]!=4;
    failures += ![scanner scanUpToString:@";" intoString:NULL] || [scanner scanLocation]!=7;
    failures += [scanner scanUpToString:@";" intoString:NULL] || [scanner scanString:@";" intoString:NULL];
    printf("S5LBOX-HLE-SCANNER-STRING %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures+scanner_numeric_smoke()+date_formatter_smoke();
}

extern void *CGImageGetDataProvider(void *image);
extern unsigned CGImageGetAlphaInfo(void *image);
extern void *CGImageCreateWithImageInRect(void *image,CGRect rect);
extern void *CGImageGetColorSpace(void *image);
extern void *CGImageCreateCopyWithColorSpace(void *image,void *space);
extern void *CGImageCreateCopyWithColorSpace(void *image,void *space);
// Synthetic two-pixel RGB JPEG; no third-party artwork or metadata.
static const unsigned char alpha_fixture_jpeg[]={
    0xff,0xd8,0xff,0xe0,0x00,0x10,0x4a,0x46,0x49,0x46,0x00,0x01,0x01,0x00,0x00,0x01,
    0x00,0x01,0x00,0x00,0xff,0xdb,0x00,0x43,0x00,0x03,0x02,0x02,0x03,0x02,0x02,0x03,
    0x03,0x03,0x03,0x04,0x03,0x03,0x04,0x05,0x08,0x05,0x05,0x04,0x04,0x05,0x0a,0x07,
    0x07,0x06,0x08,0x0c,0x0a,0x0c,0x0c,0x0b,0x0a,0x0b,0x0b,0x0d,0x0e,0x12,0x10,0x0d,
    0x0e,0x11,0x0e,0x0b,0x0b,0x10,0x16,0x10,0x11,0x13,0x14,0x15,0x15,0x15,0x0c,0x0f,
    0x17,0x18,0x16,0x14,0x18,0x12,0x14,0x15,0x14,0xff,0xdb,0x00,0x43,0x01,0x03,0x04,
    0x04,0x05,0x04,0x05,0x09,0x05,0x05,0x09,0x14,0x0d,0x0b,0x0d,0x14,0x14,0x14,0x14,
    0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,
    0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,
    0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0x14,0xff,0xc0,
    0x00,0x11,0x08,0x00,0x01,0x00,0x02,0x03,0x01,0x22,0x00,0x02,0x11,0x01,0x03,0x11,
    0x01,0xff,0xc4,0x00,0x1f,0x00,0x00,0x01,0x05,0x01,0x01,0x01,0x01,0x01,0x01,0x00,
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x01,0x02,0x03,0x04,0x05,0x06,0x07,0x08,0x09,
    0x0a,0x0b,0xff,0xc4,0x00,0xb5,0x10,0x00,0x02,0x01,0x03,0x03,0x02,0x04,0x03,0x05,
    0x05,0x04,0x04,0x00,0x00,0x01,0x7d,0x01,0x02,0x03,0x00,0x04,0x11,0x05,0x12,0x21,
    0x31,0x41,0x06,0x13,0x51,0x61,0x07,0x22,0x71,0x14,0x32,0x81,0x91,0xa1,0x08,0x23,
    0x42,0xb1,0xc1,0x15,0x52,0xd1,0xf0,0x24,0x33,0x62,0x72,0x82,0x09,0x0a,0x16,0x17,
    0x18,0x19,0x1a,0x25,0x26,0x27,0x28,0x29,0x2a,0x34,0x35,0x36,0x37,0x38,0x39,0x3a,
    0x43,0x44,0x45,0x46,0x47,0x48,0x49,0x4a,0x53,0x54,0x55,0x56,0x57,0x58,0x59,0x5a,
    0x63,0x64,0x65,0x66,0x67,0x68,0x69,0x6a,0x73,0x74,0x75,0x76,0x77,0x78,0x79,0x7a,
    0x83,0x84,0x85,0x86,0x87,0x88,0x89,0x8a,0x92,0x93,0x94,0x95,0x96,0x97,0x98,0x99,
    0x9a,0xa2,0xa3,0xa4,0xa5,0xa6,0xa7,0xa8,0xa9,0xaa,0xb2,0xb3,0xb4,0xb5,0xb6,0xb7,
    0xb8,0xb9,0xba,0xc2,0xc3,0xc4,0xc5,0xc6,0xc7,0xc8,0xc9,0xca,0xd2,0xd3,0xd4,0xd5,
    0xd6,0xd7,0xd8,0xd9,0xda,0xe1,0xe2,0xe3,0xe4,0xe5,0xe6,0xe7,0xe8,0xe9,0xea,0xf1,
    0xf2,0xf3,0xf4,0xf5,0xf6,0xf7,0xf8,0xf9,0xfa,0xff,0xc4,0x00,0x1f,0x01,0x00,0x03,
    0x01,0x01,0x01,0x01,0x01,0x01,0x01,0x01,0x01,0x00,0x00,0x00,0x00,0x00,0x00,0x01,
    0x02,0x03,0x04,0x05,0x06,0x07,0x08,0x09,0x0a,0x0b,0xff,0xc4,0x00,0xb5,0x11,0x00,
    0x02,0x01,0x02,0x04,0x04,0x03,0x04,0x07,0x05,0x04,0x04,0x00,0x01,0x02,0x77,0x00,
    0x01,0x02,0x03,0x11,0x04,0x05,0x21,0x31,0x06,0x12,0x41,0x51,0x07,0x61,0x71,0x13,
    0x22,0x32,0x81,0x08,0x14,0x42,0x91,0xa1,0xb1,0xc1,0x09,0x23,0x33,0x52,0xf0,0x15,
    0x62,0x72,0xd1,0x0a,0x16,0x24,0x34,0xe1,0x25,0xf1,0x17,0x18,0x19,0x1a,0x26,0x27,
    0x28,0x29,0x2a,0x35,0x36,0x37,0x38,0x39,0x3a,0x43,0x44,0x45,0x46,0x47,0x48,0x49,
    0x4a,0x53,0x54,0x55,0x56,0x57,0x58,0x59,0x5a,0x63,0x64,0x65,0x66,0x67,0x68,0x69,
    0x6a,0x73,0x74,0x75,0x76,0x77,0x78,0x79,0x7a,0x82,0x83,0x84,0x85,0x86,0x87,0x88,
    0x89,0x8a,0x92,0x93,0x94,0x95,0x96,0x97,0x98,0x99,0x9a,0xa2,0xa3,0xa4,0xa5,0xa6,
    0xa7,0xa8,0xa9,0xaa,0xb2,0xb3,0xb4,0xb5,0xb6,0xb7,0xb8,0xb9,0xba,0xc2,0xc3,0xc4,
    0xc5,0xc6,0xc7,0xc8,0xc9,0xca,0xd2,0xd3,0xd4,0xd5,0xd6,0xd7,0xd8,0xd9,0xda,0xe2,
    0xe3,0xe4,0xe5,0xe6,0xe7,0xe8,0xe9,0xea,0xf2,0xf3,0xf4,0xf5,0xf6,0xf7,0xf8,0xf9,
    0xfa,0xff,0xda,0x00,0x0c,0x03,0x01,0x00,0x02,0x11,0x03,0x11,0x00,0x3f,0x00,0xe7,
    0xe8,0xa2,0x8a,0xfd,0xcc,0xfc,0x70,0xff,0xd9,
};
extern unsigned CGImageGetWidth(void *image),CGImageGetHeight(void *image);
static unsigned sized_text_smoke(void) {
    unsigned failures=0;
    void *space=CGColorSpaceCreateDeviceRGB();
    unsigned char pixels[100*36*4]={0};
    void *ctx=CGBitmapContextCreate(pixels,100,36,8,400,space,1);
    UIGraphicsPushContext(ctx);
    [[UIColor whiteColor] setFill];
    UIFont *font=[UIFont systemFontOfSize:20];
    NSString *text=@"Sample text";
    CGSize measured=[text sizeWithFont:font forWidth:75 lineBreakMode:3];
    failures+=measured.width<=0 || measured.width>75 || measured.height<=0;
    float actual=0;
    CGSize fit=[text sizeWithFont:font minFontSize:10 actualFontSize:&actual forWidth:64 lineBreakMode:4];
    failures+=actual<10 || actual>=20 || fit.width>64;
    CGSize drawn=[text drawAtPoint:(CGPoint){0,0} forWidth:96 withFont:font
        fontSize:13 lineBreakMode:2 baselineAdjustment:0];
    failures+=drawn.height<=0 || drawn.width<=0 || drawn.width>96;
    float drawnSize=0;
    drawn=[text drawAtPoint:(CGPoint){1,1} forWidth:64 withFont:font
        minFontSize:10 actualFontSize:&drawnSize lineBreakMode:4 baselineAdjustment:1];
    failures+=drawnSize!=actual || drawn.width!=fit.width || drawn.height!=fit.height || [font pointSize]!=20;
    unsigned visible=0;
    for(unsigned i=3;i<sizeof pixels;i+=4) visible+=pixels[i]>0;
    failures+=visible==0;
    UIGraphicsPopContext();
    CGContextRelease(ctx);
    CGColorSpaceRelease(space);
    printf("S5LBOX-HLE-SIZED-TEXT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
extern void *CGPathCreateMutable(void);
extern void CGPathMoveToPoint(void *,const void *,float,float);
extern void CGPathAddLineToPoint(void *,const void *,float,float);
extern void CGPathCloseSubpath(void *);
extern void CGPathRelease(void *);
extern void CGContextBeginPath(void *);
extern void CGContextAddPath(void *,const void *);
extern void CGContextMoveToPoint(void *,float,float);
extern void CGContextAddArc(void *,float,float,float,float,float,int);
extern void CGContextAddArcToPoint(void *,float,float,float,float,float);
extern void CGContextAddLineToPoint(void *,float,float);
extern void CGContextSetRGBStrokeColor(void *,float,float,float,float);
extern void CGContextSetLineWidth(void *,float);
extern void CGContextStrokePath(void *);
extern void CGContextAddRect(void *,CGRect);
extern void CGContextClip(void *);
extern void CGContextFillPath(void *);
extern void CGContextEOFillPath(void *);
extern _Bool CGContextIsPathEmpty(void *);
extern void CGContextSetAlpha(void *,float);
extern void CGContextBeginTransparencyLayer(void *,void *);
extern void CGContextEndTransparencyLayer(void *);
extern void *CGGradientCreateWithColorComponents(void *,const float *,const float *,unsigned);
extern void *CGGradientCreateWithColors(void *,id,const float *);
extern void *CGGradientRetain(void *);
extern void CGGradientRelease(void *);
extern void CGContextDrawLinearGradient(void *,void *,CGPoint,CGPoint,unsigned);
extern void CGContextDrawTiledImage(void *,CGRect,void *);
extern void CGContextClipToMask(void *,CGRect,void *);
extern const float *CGImageGetDecode(void *);
extern void CGContextSetLineDash(void *,float,const float *,unsigned);
extern void *CGPathCreateCopy(void *);
extern void CGPathAddPath(void *,const TextTransform *,void *);
extern _Bool CGPathContainsPoint(void *,const TextTransform *,CGPoint,_Bool);

static unsigned quartz_paint_smoke(void) {
    unsigned failures=0;
    void *rgb=CGColorSpaceCreateDeviceRGB();
    unsigned char pixels[4][8][4]={0};
    void *c=CGBitmapContextCreate(pixels,8,4,8,32,rgb,1);
    float colors[]={1,0,0,1, 0,1,0,1, 0,0,1,1};
    float loc[]={0,0.25f,1};
    void *g=CGGradientCreateWithColorComponents(rgb,colors,loc,3);
    failures+=!g || CGGradientRetain(g)!=g;
    CGGradientRelease(g);
    colors[0]=0; loc[1]=0.75f;
    CGContextSaveGState(c);
    CGContextTranslateCTM(c,1,0);
    CGContextDrawLinearGradient(c,g,(CGPoint){0.5f,0},(CGPoint){4.5f,0},0);
    CGContextRestoreGState(c);
    CGGradientRelease(g);
    failures+=pixels[0][0][3] || pixels[0][6][3] || pixels[0][1][0]<250 ||
              pixels[0][2][1]<250 || pixels[0][5][2]<250;
    id red=[[UIColor colorWithRed:1 green:0 blue:0 alpha:1] CGColor];
    id blue=[[UIColor colorWithRed:0 green:0 blue:1 alpha:1] CGColor];
    g=CGGradientCreateWithColors(0,[NSArray arrayWithObjects:red,blue,0],0);
    CGContextDrawLinearGradient(c,g,(CGPoint){2,0},(CGPoint){5,0},3);
    CGGradientRelease(g);
    failures+=pixels[0][0][0]<250 || pixels[0][7][2]<250 ||
              pixels[0][3][0]<125 || pixels[0][3][0]>130 || pixels[0][3][2]<125;
    // The tile origin is fixed in user space, including negative indices.
    unsigned char texels[8]={0,255,0,255, 0,0,255,255};
    void *tileCtx=CGBitmapContextCreate(texels,2,1,8,8,rgb,1);
    void *tile=CGBitmapContextCreateImage(tileCtx);
    CGContextRelease(tileCtx);
    CGContextDrawTiledImage(c,(CGRect){{1,0},{2,1}},tile);
    CGImageRelease(tile);
    failures+=pixels[1][0][2]<250 || pixels[2][1][1]<250 || pixels[0][7][1]<250;
    memset(pixels,0,sizeof pixels);
    float dash[]={2};
    CGContextSetLineDash(c,0,dash,1);
    CGContextMoveToPoint(c,0,1.5f);
    CGContextAddLineToPoint(c,8,1.5f);
    CGContextStrokePath(c);
    failures+=pixels[2][0][3]<250 || pixels[2][2][3] || pixels[2][4][3]<250 || pixels[2][7][3];
    CGContextSetLineDash(c,0,0,0);
    CGContextRelease(c); CGColorSpaceRelease(rgb);
    printf("S5LBOX-HLE-QUARTZ-PAINT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

static unsigned path_smoke(void) {
    unsigned failures=0;
    unsigned char px[16][16][4]={0};
    void *space=CGColorSpaceCreateDeviceRGB();
    void *c=CGBitmapContextCreate(px,16,16,8,64,space,1);
    CGRect all={{0,0},{16,16}};
    void *triangle=CGPathCreateMutable();
    CGPathMoveToPoint(triangle,0,0,0);
    CGPathAddLineToPoint(triangle,0,12,0);
    CGPathAddLineToPoint(triangle,0,0,12);
    CGPathCloseSubpath(triangle);
    void *copy=CGPathCreateCopy(triangle);
    CGPathAddPath(triangle,0,copy);
    TextTransform shift={1,0,0,1,-20,0};
    failures+=!CGPathContainsPoint(copy,&shift,(CGPoint){22,2},0);
    failures+=CGPathContainsPoint(copy,0,(CGPoint){11,11},0);
    failures+=CGPathContainsPoint(triangle,0,(CGPoint){2,2},1);
    CGPathRelease(triangle);
    triangle=copy;
    CGContextSaveGState(c);
    CGContextTranslateCTM(c,2,1);
    CGContextBeginPath(c);
    CGContextAddPath(c,triangle);
    CGPathRelease(triangle);
    // The path survives restoring the graphics state and keeps its CTM.
    CGContextRestoreGState(c);
    failures += CGContextIsPathEmpty(c);
    CGContextSaveGState(c);
    CGContextClip(c);
    failures += !CGContextIsPathEmpty(c);
    CGContextSetRGBFillColor(c,1,0,0,1);
    CGContextFillRect(c,all);
    failures += px[13][3][0]<250 || px[13][1][3] || px[13][14][3] || px[1][3][3];
    CGContextRestoreGState(c);
    CGContextBeginPath(c);
    CGContextAddRect(c,all);
    CGContextAddRect(c,(CGRect){{2,2},{12,12}});
    CGContextSetRGBFillColor(c,0,1,0,1);
    CGContextEOFillPath(c);
    failures += px[1][15][1]<250 || px[8][8][3] || px[13][3][0]<250;
    CGContextSetRGBStrokeColor(c,0,0,1,1);
    CGContextSetLineWidth(c,2);
    CGContextMoveToPoint(c,2,8);
    CGContextAddLineToPoint(c,8,8);
    CGContextAddArcToPoint(c,12,8,12,12,2);
    CGContextStrokePath(c);
    failures += px[7][5][2]<250 || px[8][5][2]<250 || px[9][5][2]!=0;
    memset(px,0,sizeof(px));
    CGContextAddArc(c,8,8,5,0,6.2831855f,0);
    CGContextFillPath(c);
    failures += px[7][7][1]<250 || px[1][1][3];
    memset(px,0,sizeof(px));
    CGContextSetAlpha(c,0.5f);
    CGContextBeginTransparencyLayer(c,0);
    CGContextFillRect(c,(CGRect){{0,0},{12,16}});
    CGContextSetRGBFillColor(c,0,0,1,1);
    CGContextBeginTransparencyLayer(c,0);
    CGContextFillRect(c,(CGRect){{4,0},{12,16}});
    CGContextEndTransparencyLayer(c);
    failures += px[8][1][3]!=0 || px[8][8][3]!=0;
    CGContextEndTransparencyLayer(c);
    failures += px[8][1][1]<120 || px[8][8][2]<120 || px[8][8][1]!=0;
    for (int x=0;x<16;x++) failures += px[8][x][3]<126 || px[8][x][3]>128;
    CGContextRelease(c);
    CGColorSpaceRelease(space);
    printf("S5LBOX-HLE-PATH %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned pattern_smoke(void) {
    unsigned failures=0;
    unsigned char pixels[]={255,0,0,255,0,255,0,255};
    void *space=CGColorSpaceCreateDeviceRGB();
    void *source=CGBitmapContextCreate(pixels,2,1,8,8,space,1);
    void *image=CGBitmapContextCreateImage(source);
    UIColor *color=[UIColor colorWithPatternImage:[UIImage imageWithCGImage:image]];
    CGImageRelease(image);
    CGContextRelease(source);
    UIColor *dim=[color colorWithAlphaComponent:0.5f];
    failures += !color || !dim || CGColorGetNumberOfComponents([dim CGColor])!=1;
    failures += CGColorGetComponents([dim CGColor])[0]!=0.5f;
    failures += CGColorEqualToColor([color CGColor],[dim CGColor]);
    UIView *panel=[[UIView alloc] initWithFrame:(CGRect){{0,0},{5,1}}];
    [panel setBackgroundColor:color];
    failures += !CGColorEqualToColor([[panel backgroundColor] CGColor],[color CGColor]);
    [panel setBackgroundColor:[UIColor whiteColor]];
    failures += CGColorGetNumberOfComponents([[panel backgroundColor] CGColor])!=4;
    [panel release];
    unsigned char target[20]={0};
    void *ctx=CGBitmapContextCreate(target,5,1,8,20,space,1);
    UIGraphicsPushContext(ctx);
    [color setFill];
    CGContextFillRect(ctx,(CGRect){{0,0},{1,1}});
    CGContextSaveGState(ctx);
    CGContextSetRGBFillColor(ctx,0,0,1,1);
    CGContextFillRect(ctx,(CGRect){{4,0},{1,1}});
    CGContextRestoreGState(ctx);
    CGContextFillRect(ctx,(CGRect){{1,0},{3,1}});
    failures += target[0]<250 || target[5]<250 || target[8]<250 || target[13]<250 || target[18]<250;
    failures += target[1]!=0 || target[4]!=0 || target[10]!=0 || target[12]!=0 || target[16]!=0;
    UIGraphicsPopContext();
    CGContextRelease(ctx);
    CGColorSpaceRelease(space);
    printf("S5LBOX-HLE-PATTERN %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned png_export_smoke(void) {
    unsigned char pixels[]={255,0,0,255,64,32,0,128,0,0,0,0,1,1,1,1};
    void *space=CGColorSpaceCreateDeviceRGB();
    void *context=CGBitmapContextCreate(pixels,2,2,8,8,space,1);
    unsigned failures = CGBitmapContextCreate(pixels,0,0,8,0,space,1)!=NULL;
    failures += CGBitmapContextCreate(pixels,2,2,8,4,space,1)!=NULL;
    failures += CGBitmapContextCreate(NULL,0x40000001u,1,8,0,space,1)!=NULL;
    failures += CGBitmapContextCreate(NULL,1,0x40000001u,8,4,space,1)!=NULL;
    CGContextTranslateCTM(NULL,0,0);
    CGContextScaleCTM(NULL,1,-1);
    CGContextSaveGState(NULL);
    CGContextRestoreGState(NULL);
    void *cg=CGBitmapContextCreateImage(context);
    UIImage *image=[UIImage imageWithCGImage:cg];
    NSData *png=UIImagePNGRepresentation(image);
    failures+=!png || [png length]<8;
    const unsigned char magic[]={137,80,78,71,13,10,26,10};
    if (!failures) failures += memcmp([png bytes],magic,8)!=0;
    UIImage *decoded=[UIImage imageWithData:png];
    void *decodedCG=[decoded CGImage];
    failures += !decodedCG || CGImageGetWidth(decodedCG)!=2 || CGImageGetHeight(decodedCG)!=2;
    if (decodedCG) {
        NSData *data=CGDataProviderCopyData(CGImageGetDataProvider(decodedCG));
        failures += [data length]!=sizeof(pixels);
        if ([data length]==sizeof(pixels)) failures += memcmp([data bytes],pixels,sizeof(pixels))!=0;
        [data release];
    }
    NSData *source=CGDataProviderCopyData(CGImageGetDataProvider(cg));
    failures += memcmp([source bytes],pixels,sizeof(pixels))!=0;
    [source release];
    failures += UIImagePNGRepresentation(0)!=0;
    UIImage *empty=[[UIImage alloc] init];
    failures += UIImagePNGRepresentation(empty)!=0;
    [empty release];
    failures += CGImageGetAlphaInfo(cg)!=1 || CGImageGetAlphaInfo(decodedCG)!=1;
    NSData *jpeg=[NSData dataWithBytes:alpha_fixture_jpeg length:sizeof(alpha_fixture_jpeg)];
    UIImage *opaque=[UIImage imageWithData:jpeg];
    void *opaqueCG=[opaque CGImage];
    failures += !opaqueCG || CGImageGetAlphaInfo(opaqueCG)!=5;
    failures += CGImageGetAlphaInfo([[UIImage imageWithData:UIImagePNGRepresentation(opaque)] CGImage])!=5;
    void *crop=CGImageCreateWithImageInRect(opaqueCG,(CGRect){{0,0},{1,1}});
    void *copy=CGImageCreateCopyWithColorSpace(opaqueCG,space);
    failures += CGImageGetAlphaInfo(crop)!=5 || CGImageGetAlphaInfo(copy)!=5;
    CGImageRelease(crop); CGImageRelease(copy);
    // RGBX's unused component is not transparent alpha, even when zero.
    unsigned char rgbx[]={24,48,96,0,12,30,60,17};
    void *opaqueContext=CGBitmapContextCreate(rgbx,2,1,8,8,space,5);
    void *bitmap=CGBitmapContextCreateImage(opaqueContext);
    failures += CGImageGetAlphaInfo(bitmap)!=5;
    NSData *opaquePixels=CGDataProviderCopyData(CGImageGetDataProvider(bitmap));
    const unsigned char expected[]={24,48,96,255,12,30,60,255};
    failures += [opaquePixels length]!=8 || memcmp([opaquePixels bytes],expected,8)!=0;
    failures += rgbx[3]!=0 || rgbx[7]!=17;
    [opaquePixels release]; CGImageRelease(bitmap); CGContextRelease(opaqueContext);
    CGImageRelease(cg); CGContextRelease(context); CGColorSpaceRelease(space);
    printf("S5LBOX-HLE-PNG-EXPORT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

static unsigned thread_identity_smoke(void) {
    ThreadIdentityProbe *target=[[ThreadIdentityProbe alloc] init];
    NSThread *worker=[[NSThread alloc] initWithTarget:target selector:@selector(worker:) object:0];
    [target release];
    unsigned failures=[worker isMainThread];
    [worker start];
    for (unsigned i=0;i<1000 && ![worker isFinished];i++) [NSThread sleepForTimeInterval:0.001];
    failures += ![worker isFinished] || [worker isExecuting] || [worker isMainThread];
    failures += observedWorkerThread!=worker || observedMainThread!=[NSThread currentThread];
    failures += observedMainThread!=[NSThread mainThread] || ![NSThread isMainThread];
    failures += ![observedMainThread isMainThread] || threadIdentityFailures;
    [worker release];
    printf("S5LBOX-HLE-THREAD-IDENTITY %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

static unsigned file_manager_lifetime_smoke(void) {
    NSFileManager *shared=[NSFileManager defaultManager];
    unsigned failures=!shared || ![shared fileExistsAtPath:@"/var/mobile"];
    id pool=[[NSAutoreleasePool alloc] init];
    failures += [shared retain]!=shared || [shared autorelease]!=shared;
    [shared release]; [shared release];
    [pool release];
    failures += shared!=[NSFileManager defaultManager] || ![shared fileExistsAtPath:@"/var/mobile"];
    FileManagerProbe *ordinary=[[FileManagerProbe alloc] init];
    failures += ordinary==shared || [ordinary retainCount]!=1;
    [ordinary retain]; failures += [ordinary retainCount]!=2;
    [ordinary release]; failures += [ordinary retainCount]!=1;
    pool=[[NSAutoreleasePool alloc] init];
    [ordinary autorelease]; [pool release];
    failures += ordinaryManagerDeallocations!=1;
    printf("S5LBOX-HLE-FILEMANAGER-LIFETIME %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

static unsigned thread_dispatch_smoke(void) {
    unsigned failures=0;
    DispatchProbe *main=[[DispatchProbe alloc] init];
    main->expected=[NSThread mainThread];
    main->order=[NSMutableString stringWithString:@""];
    [main performSelector:@selector(record:) onThread:main->expected withObject:@"A" waitUntilDone:1];
    failures += main->calls!=1;
    [main performSelector:@selector(record:) onThread:main->expected withObject:@"B" waitUntilDone:0];
    failures += main->calls!=1 || [main retainCount]!=2;
    [NSObject cancelPreviousPerformRequestsWithTarget:main];
    failures += [main retainCount]!=2;
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    failures += main->calls!=2 || [main retainCount]!=1;
    [DispatchProbe performSelector:@selector(recordClass:) onThread:main->expected withObject:@"class" waitUntilDone:1];
    failures += dispatchClassCalls!=1;

    DispatchProbe *background=[[DispatchProbe alloc] init];
    background->order=[NSMutableString stringWithString:@""];
    NSThread *worker=[[NSThread alloc] initWithTarget:background selector:@selector(worker:) object:0];
    [worker start];
    for (unsigned i=0;i<1000 && !background->ready;i++) [NSThread sleepForTimeInterval:0.001];
    failures += !background->ready;
    [background performSelector:@selector(record:) onThread:worker withObject:@"1" waitUntilDone:1];
    failures += background->calls!=1;
    [background performSelector:@selector(record:) onThread:worker withObject:@"2" waitUntilDone:0];
    [background performSelector:@selector(record:) onThread:worker withObject:@"3" waitUntilDone:1];
    failures += ![background->order isEqualToString:@"123"] || background->failures || background->calls!=3;
    // Synchronous worker-to-main delivery must let the main loop run the callback.
    [background performSelector:@selector(sendToMain:) onThread:worker withObject:main waitUntilDone:0];
    for (unsigned i=0;i<1000 && main->calls!=3;i++)
        [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.002]];
    failures += main->calls!=3 || main->failures || ![main->order isEqualToString:@"ABD"];
    background->stop=1;
    for (unsigned i=0;i<1000 && ![worker isFinished];i++) [NSThread sleepForTimeInterval:0.001];
    failures += ![worker isFinished] || [background retainCount]!=1 || [main retainCount]!=1;
    // Legacy apps sometimes supply an object even for a parameterless selector.
    // The object must stay alive while queued and be released after delivery.
    id unused=[[NSObject alloc] init];
    [main performSelector:@selector(recordWithoutArgument) withObject:unused afterDelay:0];
    failures += main->calls!=3 || [unused retainCount]!=2 || [main retainCount]!=2;
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    failures += main->calls!=4 || [unused retainCount]!=1 || [main retainCount]!=1;
    [main performSelector:@selector(recordWithoutArgument) onThread:main->expected withObject:unused waitUntilDone:0];
    failures += main->calls!=4 || [unused retainCount]!=2;
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    failures += main->calls!=5 || [unused retainCount]!=1;
    [main performSelector:@selector(recordWithoutArgument) onThread:main->expected withObject:unused waitUntilDone:1];
    failures += main->calls!=6 || main->failures || ![main->order isEqualToString:@"ABDNNN"];
    [unused release];
    [worker release]; [background release]; [main release];
    printf("S5LBOX-HLE-THREAD-DISPATCH %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

typedef struct {
    int version;
    const void *(*retain)(const void *,const void *);
    void (*release)(const void *,const void *);
    id (*copyDescription)(const void *);
    int (*compare)(const void *,const void *,void *);
} HeapCallbacks;
typedef struct {
    int version; void *info;
    const void *(*retain)(const void *);
    void (*release)(const void *);
    id (*copyDescription)(const void *);
} HeapContext;
extern id CFBinaryHeapCreate(const void *,int,const HeapCallbacks *,const HeapContext *);
extern id CFBinaryHeapCreateCopy(const void *,int,id);
extern int CFBinaryHeapGetCount(id),CFBinaryHeapGetCountOfValue(id,const void *);
extern unsigned CFBinaryHeapGetTypeID(void);
extern unsigned char CFBinaryHeapContainsValue(id,const void *);
extern const void *CFBinaryHeapGetMinimum(id);
extern unsigned char CFBinaryHeapGetMinimumIfPresent(id,const void **);
extern void CFBinaryHeapGetValues(id,const void **);
extern void CFBinaryHeapApplyFunction(id,void (*)(const void *,void *),void *);
extern void CFBinaryHeapAddValue(id,const void *),CFBinaryHeapRemoveMinimumValue(id),CFBinaryHeapRemoveAllValues(id);
extern const HeapCallbacks kCFStringBinaryHeapCallBacks;
extern id CFRetain(id);
extern void CFRelease(id);
@interface NSOperation : NSObject
- (BOOL)isReady;
- (BOOL)isExecuting;
- (BOOL)isFinished;
- (BOOL)isCancelled;
- (void)start;
- (void)cancel;
- (void)addDependency:(NSOperation *)op;
- (void)removeDependency:(NSOperation *)op;
- (id)dependencies;
- (void)setQueuePriority:(int)priority;
- (void)waitUntilFinished;
@end
@interface NSMethodSignature : NSObject
+ (id)signatureWithObjCTypes:(const char *)signature;
- (unsigned)methodReturnLength;
- (unsigned)frameLength;
@end
@interface NSInvocation : NSObject
+ (id)invocationWithMethodSignature:(id)signature;
- (void)setTarget:(id)target;
- (void)setSelector:(SEL)selector;
- (SEL)selector;
- (void)invoke;
- (void)invokeWithTarget:(id)target;
- (void)setArgument:(const void *)ptr atIndex:(int)index;
- (void)getArgument:(void *)ptr atIndex:(int)index;
- (void)getReturnValue:(void *)ptr;
- (void)retainArguments;
- (BOOL)argumentsRetained;
@end
@interface InvocationProbe : NSObject
@end
@implementation InvocationProbe
- (long long)sum:(signed char)a wide:(long long)b extra:(int)c {
    return a+b+c;
}
- (id)first:(id)a or:(id)b { return a?a:b; }
@end
@interface ForwardingProbe : NSObject {
@public InvocationProbe *destination;
    unsigned forwards;
}
@end
@implementation ForwardingProbe
- (id)forwardingTargetForSelector:(SEL)selector {
    return selector==@selector(first:or:) ? destination : 0;
}
- (id)methodSignatureForSelector:(SEL)selector {
    return [destination methodSignatureForSelector:selector];
}
- (void)forwardInvocation:(NSInvocation *)call {
    ++forwards;
    [call retainArguments];
    [call invokeWithTarget:destination];
}
@end
extern void CCHmac(unsigned,const void *,unsigned,const void *,unsigned,void *);
static unsigned hmac_smoke(void) {
    // RFC 2202 and 4231, case 1. Check both ends and the exact write length.
    static const unsigned char sizes[]={20,16,32,48,64,28};
    static const unsigned char ends[][8]={
        {0xb6,0x17,0x31,0x86,0xf1,0x46,0xbe,0x00},
        {0x92,0x94,0x72,0x7a,0x15,0x8b,0xfc,0x9d},
        {0xb0,0x34,0x4c,0x61,0x2e,0x32,0xcf,0xf7},
        {0xaf,0xd0,0x39,0x44,0xb2,0xfa,0x9c,0xb6},
        {0x87,0xaa,0x7c,0xde,0x3a,0x12,0x68,0x54},
        {0x89,0x6f,0xb1,0x12,0x53,0x68,0x4b,0x22}
    };
    unsigned failures=0;
    unsigned char key[20],tag[65];
    memset(key,0x0b,sizeof(key));
    for (unsigned i=0;i<sizeof(sizes);++i) {
        memset(tag,0xab,sizeof(tag));
        memcpy(tag,"Hi There",8);
        CCHmac(i,key,i==1?16:20,tag,8,tag);
        failures += memcmp(tag,ends[i],4)!=0 || memcmp(tag+sizes[i]-4,ends[i]+4,4)!=0;
        failures += tag[sizes[i]]!=0xab;
    }
    CCHmac(0,0,0,0,0,tag);
    failures += memcmp(tag,"\xfb\xdb\x1d\x1b",4)!=0;
    return failures;
}
static unsigned invocation_smoke(void) {
    unsigned failures=0;
    id pool=[[NSAutoreleasePool alloc] init];
    InvocationProbe *target=[[InvocationProbe alloc] init];
    NSNull *sentinel=[[NSNull alloc] initWithCoder:0];
    failures += sentinel!=[NSNull null] || [sentinel copy]!=sentinel;
    [sentinel release];
    struct Pair { int a,b; } values={1,2},unboxed={0,0};
    char encoding[]="{Pair=ii}";
    NSValue *wrapper=[NSValue value:&values withObjCType:encoding];
    NSValue *otherBox=[NSValue valueWithBytes:&values objCType:encoding];
    encoding[1]='X'; values.a=10;
    [wrapper getValue:&unboxed];
    failures += ![wrapper isEqualToValue:otherBox] || unboxed.a!=1 || unboxed.b!=2;
    failures += strcmp([wrapper objCType],"{Pair=ii}")!=0;
    CGPoint point={0,0};
    [[NSValue valueWithCGPoint:(CGPoint){3,4}] getValue:&point];
    failures += point.x!=3 || point.y!=4;
    int integer=0;
    NSValue *number=(NSValue *)[NSNumber numberWithInt:-123];
    [number getValue:&integer];
    failures += integer!=-123 || strcmp([number objCType],"i")!=0;
    SEL sum=@selector(sum:wide:extra:);
    NSMethodSignature *signature=[target methodSignatureForSelector:sum];
    failures += [signature methodReturnLength]!=8 || [signature frameLength]!=24;
    failures += [[NSMethodSignature signatureWithObjCTypes:"v8@0:4"] methodReturnLength]!=0;
    failures += [[NSMethodSignature signatureWithObjCTypes:"{CGRect={CGPoint=ff}{CGSize=ff}}8@0:4"] methodReturnLength]!=16;
    failures += [[NSRunLoop currentRunLoop] runMode:@"unknown" beforeDate:[NSDate dateWithTimeIntervalSinceNow:0.001]];
    NSInvocation *invoke=[NSInvocation invocationWithMethodSignature:signature];
    [invoke setSelector:sum]; [invoke setTarget:target];
    [invoke invoke];
    long long result=42;
    [invoke getReturnValue:&result];
    failures += result!=0 || [invoke selector]!=sum;
    signed char a=-3;
    long long b=0x100000004LL;
    int c=21;
    [invoke setArgument:&a atIndex:2];
    [invoke setArgument:&b atIndex:3];
    [invoke setArgument:&c atIndex:4];
    [invoke invoke];
    [invoke getReturnValue:&result];
    failures += result!=b+18;
    result=0;
    [invoke getArgument:&result atIndex:3];
    failures += result!=b;
    SEL pick=@selector(first:or:);
    invoke=[NSInvocation invocationWithMethodSignature:[target methodSignatureForSelector:pick]];
    [invoke setSelector:pick];
    id arg=[[NSObject alloc] init];
    [invoke setArgument:&arg atIndex:3];
    [invoke retainArguments]; [invoke retainArguments];
    failures += ![invoke argumentsRetained] || [arg retainCount]!=2;
    id other=@"Replacement",value=0;
    [invoke setArgument:&other atIndex:3];
    failures += [arg retainCount]!=1;
    [arg release];
    [invoke invokeWithTarget:target];
    [invoke getReturnValue:&value];
    failures += value!=other;
    ForwardingProbe *proxy=[[ForwardingProbe alloc] init];
    proxy->destination=target;
    // The wide argument spans r3 and the stack. The result uses r0 and r1.
    result=[(id)proxy sum:a wide:b extra:c];
    failures += result!=b+18 || proxy->forwards!=1;
    failures += [(id)proxy first:0 or:other]!=other || proxy->forwards!=1;
    [proxy release];
    [pool release];
    failures += [target retainCount]!=1;
    [target release];
    printf("S5LBOX-HLE-INVOCATION %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface NSInvocationOperation : NSOperation
- (id)initWithTarget:(id)target selector:(SEL)selector object:(id)argument;
- (id)result;
@end
@interface NSOperationQueue : NSObject
+ (NSOperationQueue *)mainQueue;
+ (NSOperationQueue *)currentQueue;
- (void)setSuspended:(BOOL)value;
- (BOOL)isSuspended;
- (unsigned)operationCount;
- (id)operations;
- (void)setMaxConcurrentOperationCount:(int)value;
- (int)maxConcurrentOperationCount;
- (void)addOperation:(NSOperation *)job;
- (void)cancelAllOperations;
- (void)waitUntilAllOperationsAreFinished;
@end
static volatile int jobOrder,jobErrors,operationIsDone;
static NSOperationQueue *workerQueue;
@interface JobProbe : NSObject
@end
@implementation JobProbe
- (id)record:(id)value {
    jobErrors += [NSOperationQueue currentQueue]!=workerQueue || [NSThread isMainThread];
    jobOrder=jobOrder*10+([value isEqualToString:@"One"]?1:2);
    return value;
}
- (void)onMain {
    jobErrors += ![NSThread isMainThread] || [NSOperationQueue currentQueue]!=[NSOperationQueue mainQueue];
    operationIsDone=1;
}
@end
@interface CustomJob : NSOperation @end
@interface AsyncJob : NSOperation { BOOL finished; }
@end
@implementation AsyncJob
- (BOOL)isConcurrent { return 1; }
- (BOOL)isFinished { return finished; }
- (void)finish:(id)unused { finished=1; }
- (void)start { [self performSelector:@selector(finish:) withObject:0 afterDelay:0.005]; }
@end
@implementation CustomJob
- (void)main {
    jobErrors += ![self isExecuting] || [self isFinished] || [NSThread isMainThread];
    jobOrder=jobOrder*10+3;
}
@end
static unsigned operation_smoke(void) {
    unsigned failures=0;
    jobOrder=jobErrors=operationIsDone=0;
    JobProbe *probe=[[JobProbe alloc] init];
    failures += [probe methodSignatureForSelector:@selector(record:)]==0;
    failures += [probe methodSignatureForSelector:sel_registerName("nonexistentMethod") ]!=0;
    workerQueue=[[NSOperationQueue alloc] init];
    [workerQueue setSuspended:1];
    [workerQueue setMaxConcurrentOperationCount:1];
    NSInvocationOperation *first=[[NSInvocationOperation alloc] initWithTarget:probe selector:@selector(record:) object:@"One"];
    NSInvocationOperation *second=[[NSInvocationOperation alloc] initWithTarget:probe selector:@selector(record:) object:@"Two"];
    CustomJob *third=[[CustomJob alloc] init];
    [second addDependency:first]; [second addDependency:first];
    [third addDependency:second];
    [second setQueuePriority:8];
    [workerQueue addOperation:third]; [workerQueue addOperation:second]; [workerQueue addOperation:first];
    failures += [workerQueue operationCount]!=3 || [[workerQueue operations] count]!=3;
    failures += [[second dependencies] count]!=1 || [second isReady] || ![first isReady];
    failures += ![workerQueue isSuspended] || [workerQueue maxConcurrentOperationCount]!=1 || jobOrder!=0;
    [workerQueue setSuspended:0]; [workerQueue waitUntilAllOperationsAreFinished];
    failures += jobOrder!=123 || ![first isFinished] || ![third isFinished] || [workerQueue operationCount]!=0;
    failures += ![[second result] isEqualToString:@"Two"] || [second isExecuting];
    [first release]; [second release]; [third release];
    [workerQueue setSuspended:1];
    CustomJob *aborted=[[CustomJob alloc] init]; [workerQueue addOperation:aborted];
    [workerQueue cancelAllOperations]; [workerQueue setSuspended:0]; [aborted waitUntilFinished];
    failures += ![aborted isFinished] || ![aborted isCancelled] || jobOrder!=123;
    [workerQueue waitUntilAllOperationsAreFinished];
    AsyncJob *asyncWorker=[[AsyncJob alloc] init];
    [workerQueue addOperation:asyncWorker];
    [workerQueue waitUntilAllOperationsAreFinished];
    failures += ![asyncWorker isFinished];
    [asyncWorker release];
    [aborted release]; [workerQueue release]; workerQueue=0;
    AsyncJob *asyncMain=[[AsyncJob alloc] init];
    [[NSOperationQueue mainQueue] addOperation:asyncMain];
    NSInvocationOperation *mainTask=[[NSInvocationOperation alloc] initWithTarget:probe selector:@selector(onMain) object:0];
    [mainTask addDependency:asyncMain];
    [[NSOperationQueue mainQueue] addOperation:mainTask];
    failures += operationIsDone!=0;
    for(unsigned i=0;i<20 && !operationIsDone;i++)
        [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    failures += ![asyncMain isFinished] || ![mainTask isFinished] || !operationIsDone || jobErrors;
    failures += [[NSOperationQueue mainQueue] operationCount]!=0;
    [asyncMain release];
    [mainTask release]; [probe release];
    printf("S5LBOX-HLE-OPERATIONS %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

extern id NSLocaleLanguageCode,NSLocaleCountryCode;
extern id CFLocaleCreate(void *,id);
extern id CFLocaleGetIdentifier(id);
extern id CFLocaleCreateCanonicalLocaleIdentifierFromString(void *,id);
@interface NSLocale : NSObject
- (id)initWithLocaleIdentifier:(id)identifier;
- (id)localeIdentifier;
- (id)objectForKey:(id)key;
@end
static unsigned locale_smoke(void) {
    unsigned failures=0;
    NSLocale *locale=[[NSLocale alloc] initWithLocaleIdentifier:@"en"];
    failures += ![[locale localeIdentifier] isEqualToString:@"en"];
    failures += [locale objectForKey:NSLocaleCountryCode]!=0;
    [locale release];
    locale=CFLocaleCreate(0,@"es-419");
    failures += ![CFLocaleGetIdentifier(locale) isEqualToString:@"es_419"];
    failures += ![[locale objectForKey:NSLocaleLanguageCode] isEqualToString:@"es"];
    failures += ![[locale objectForKey:NSLocaleCountryCode] isEqualToString:@"419"];
    CFRelease(locale);
    id name=CFLocaleCreateCanonicalLocaleIdentifierFromString(0,@"zh-hant-tw");
    failures += ![name isEqualToString:@"zh_Hant_TW"];
    CFRelease(name);
    printf("S5LBOX-HLE-LOCALE %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned heapRetains,heapReleases,heapContextCallbacks,heapComparisons;
static id heapForCallbackQuery;
static const void *heap_retain(const void *allocator,const void *value) {
    (void)allocator; heapRetains++;
    // Returning a replacement is legal; round odd pointer values up to even.
    return (const void *)(((unsigned)value+1)&~1U);
}
static void heap_release(const void *allocator,const void *value) {
    (void)allocator; (void)value; heapReleases++;
}
static const void *heap_context_retain(const void *value) { heapContextCallbacks++; return value; }
static void heap_context_release(const void *value) { (void)value; heapContextCallbacks++; }
static int heap_compare(const void *a,const void *b,void *context) {
    heapComparisons++;
    if(heapForCallbackQuery) (void)CFBinaryHeapGetCount(heapForCallbackQuery);
    unsigned x=(unsigned)a,y=(unsigned)b;
    return ((x>y)-(x<y))**(int *)context;
}
static void heap_sum(const void *value,void *context) { *(unsigned *)context+=(unsigned)value; }
static unsigned binary_heap_smoke(void) {
    unsigned failures=0;
    id heap=CFBinaryHeapCreate(NULL,1,NULL,NULL);
    failures += CFGetTypeID(heap)!=CFBinaryHeapGetTypeID() || CFBinaryHeapGetTypeID()==CFArrayGetTypeID();
    const void *minimum=(void *)99;
    failures += CFBinaryHeapGetMinimum(heap)!=NULL || CFBinaryHeapGetMinimumIfPresent(heap,&minimum);
    CFBinaryHeapRemoveMinimumValue(heap); // Empty removal is harmless.
    unsigned input[]={9,1,5,1,0};
    for(unsigned i=0;i<5;i++) CFBinaryHeapAddValue(heap,(void *)input[i]);
    failures += CFBinaryHeapGetCount(heap)!=5 || CFBinaryHeapGetCountOfValue(heap,(void *)1)!=2;
    failures += !CFBinaryHeapContainsValue(heap,(void *)5) || CFBinaryHeapContainsValue(heap,(void *)7);
    failures += !CFBinaryHeapGetMinimumIfPresent(heap,&minimum) || minimum!=NULL;
    const void *values[5]; CFBinaryHeapGetValues(heap,values);
    unsigned ordered[]={0,1,1,5,9};
    for(unsigned i=0;i<5;i++) failures += (unsigned)values[i]!=ordered[i];
    CFBinaryHeapRemoveAllValues(heap);
    for(unsigned i=0;i<512;i++) CFBinaryHeapAddValue(heap,(void *)((i*73)%257));
    unsigned previous=0;
    for(unsigned i=0;i<512;i++) {
        unsigned current=(unsigned)CFBinaryHeapGetMinimum(heap);
        failures += current<previous || CFBinaryHeapGetCount(heap)!=(int)(512-i);
        previous=current; CFBinaryHeapRemoveMinimumValue(heap);
    }
    failures += CFBinaryHeapGetCount(heap)!=0;
    failures += CFRetain(heap)!=heap; CFRelease(heap); CFRelease(heap);

    int descending=-1;
    HeapCallbacks callbacks={0,heap_retain,heap_release,NULL,heap_compare};
    HeapContext context={0,&descending,heap_context_retain,heap_context_release,NULL};
    heap=CFBinaryHeapCreate(NULL,0,&callbacks,&context); heapForCallbackQuery=heap;
    callbacks.compare=NULL; context.info=NULL; // The structs must be copied.
    unsigned objects[]={9,3,5,3};
    for(unsigned i=0;i<4;i++) CFBinaryHeapAddValue(heap,(void *)objects[i]);
    failures += heapRetains!=4 || (unsigned)CFBinaryHeapGetMinimum(heap)!=10;
    failures += CFBinaryHeapGetCountOfValue(heap,(void *)4)!=2;
    unsigned sum=0; CFBinaryHeapApplyFunction(heap,heap_sum,&sum); failures += sum!=24;
    id copy=CFBinaryHeapCreateCopy(NULL,0,heap);
    failures += heapRetains!=8 || CFBinaryHeapGetCount(copy)!=4;
    CFBinaryHeapGetValues(copy,values);
    unsigned descendingValues[]={10,6,4,4};
    for(unsigned i=0;i<4;i++) failures += (unsigned)values[i]!=descendingValues[i];
    CFBinaryHeapRemoveMinimumValue(heap);
    failures += heapReleases!=1 || (unsigned)CFBinaryHeapGetMinimum(heap)!=6;
    failures += (unsigned)CFBinaryHeapGetMinimum(copy)!=10;
    CFBinaryHeapRemoveAllValues(heap); CFBinaryHeapRemoveAllValues(heap);
    failures += heapReleases!=4;
    heapForCallbackQuery=0; CFRelease(heap); CFRelease(copy);
    // Native CF copies context.info without calling its ownership callbacks.
    failures += heapReleases!=8 || heapContextCallbacks!=0 || heapComparisons==0;

    heap=CFBinaryHeapCreate(NULL,0,&kCFStringBinaryHeapCallBacks,NULL);
    id z=[@"zebra" mutableCopy],a=[@"apple" mutableCopy];
    CFBinaryHeapAddValue(heap,z); CFBinaryHeapAddValue(heap,a);
    failures += [z retainCount]!=2 || [a retainCount]!=2;
    [z release]; [a release];
    failures += ![(id)CFBinaryHeapGetMinimum(heap) isEqualToString:@"apple"];
    CFBinaryHeapRemoveMinimumValue(heap);
    failures += ![(id)CFBinaryHeapGetMinimum(heap) isEqualToString:@"zebra"];
    CFRelease(heap);
    printf("S5LBOX-HLE-BINARY-HEAP %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

@interface CAGradientLayer : CALayer
- (void)setColors:(id)colors;
- (void)setLocations:(id)locations;
- (void)setStartPoint:(CGPoint)p;
- (void)setEndPoint:(CGPoint)p;
@end

@interface NSURLRequest : NSObject
- (BOOL)HTTPShouldHandleCookies;
+ (id)requestWithURL:(id)url;
- (double)timeoutInterval;
- (unsigned)cachePolicy;
- (id)HTTPMethod;
- (id)allHTTPHeaderFields;
- (id)valueForHTTPHeaderField:(id)key;
@end
@interface NSMutableURLRequest : NSURLRequest
- (void)setHTTPShouldHandleCookies:(BOOL)enabled;
- (void)setTimeoutInterval:(double)timeout;
- (void)setCachePolicy:(unsigned)policy;
- (void)setValue:(id)value forHTTPHeaderField:(id)key;
- (void)addValue:(id)value forHTTPHeaderField:(id)key;
@end
extern id const NSURLErrorDomain;
@interface NSHTTPCookie : NSObject
+ (id)cookieWithProperties:(id)properties;
+ (id)requestHeaderFieldsWithCookies:(id)cookies;
@end
@interface NSHTTPCookieStorage : NSObject
+ (id)sharedHTTPCookieStorage;
- (id)cookiesForURL:(id)url;
- (void)setCookie:(id)cookie;
- (void)deleteCookie:(id)cookie;
@end
@interface NSURLConnection : NSObject
+ (id)sendSynchronousRequest:(id)request returningResponse:(id *)response error:(id *)error;
+ (id)connectionWithRequest:(id)request delegate:(id)delegate;
- (id)initWithRequest:(id)request delegate:(id)delegate startImmediately:(BOOL)now;
- (NSURLRequest *)currentRequest;
- (NSURLRequest *)originalRequest;
- (void)start;
- (void)cancel;
@end
@interface OfflineRequestProbe : NSObject { @public unsigned failed,errors; }
@end
@implementation OfflineRequestProbe
- (void)connection:(NSURLConnection *)connection didFailWithError:(NSError *)error {
    failed++;
    errors += !connection || [error code]!=-1009 || ![[error domain] isEqualToString:NSURLErrorDomain];
    [connection cancel];
}
@end
static unsigned offline_request_smoke(void) {
    unsigned failures=0;
    OfflineRequestProbe *probe=[[OfflineRequestProbe alloc] init];
    id url=[NSURL URLWithString:@"https://example.invalid/"];
    NSMutableURLRequest *edit=[NSMutableURLRequest requestWithURL:url];
    [edit setTimeoutInterval:7.25];
    failures += ![edit HTTPShouldHandleCookies];
    [edit setHTTPShouldHandleCookies:0];
    NSHTTPCookieStorage *jar=[NSHTTPCookieStorage sharedHTTPCookieStorage];
    failures += jar!=[NSHTTPCookieStorage sharedHTTPCookieStorage] || [[jar cookiesForURL:url] count]!=0;
    id cookie=[NSHTTPCookie cookieWithProperties:[NSDictionary dictionaryWithObjectsAndKeys:
        @"view",@"Name",@"list",@"Value",@"example.invalid",@"Domain",@"/",@"Path",
        [NSNumber numberWithBool:1],@"Secure",0]];
    [jar setCookie:cookie]; [jar setCookie:cookie];
    id entries=[jar cookiesForURL:url];
    failures += !cookie || [entries count]!=1;
    failures += [[jar cookiesForURL:[NSURL URLWithString:@"http://example.invalid/"]] count]!=0;
    failures += [[jar cookiesForURL:[NSURL URLWithString:@"https://other.invalid/"]] count]!=0;
    id fields=[NSHTTPCookie requestHeaderFieldsWithCookies:entries];
    failures += ![[fields objectForKey:@"Cookie"] isEqualToString:@"view=list"];
    [jar deleteCookie:cookie];
    failures += [[jar cookiesForURL:url] count]!=0;
    [edit setValue:@"first" forHTTPHeaderField:@"X-Test"];
    id response=probe;
    id error=0;
    failures += !edit || [NSURLConnection sendSynchronousRequest:edit returningResponse:&response error:&error]!=0;
    failures += response!=0 || [error code]!=-1009 || ![[error domain] isEqualToString:NSURLErrorDomain];
    NSURLConnection *later=[[NSURLConnection alloc] initWithRequest:edit delegate:probe startImmediately:0];
    [edit setValue:@"second" forHTTPHeaderField:@"X-Test"];
    failures += !later || [[later originalRequest] timeoutInterval]!=7.25;
    failures += [[later originalRequest] HTTPShouldHandleCookies];
    failures += ![[[later currentRequest] valueForHTTPHeaderField:@"x-test"] isEqualToString:@"first"];
    NSURLConnection *dropped=[NSURLConnection connectionWithRequest:edit delegate:probe];
    [dropped cancel]; [dropped start];
    NSURLConnection *automatic=[NSURLConnection connectionWithRequest:edit delegate:probe];
    failures += !dropped || !automatic || probe->failed!=0;
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    failures += probe->failed!=1;
    [later start]; [later start];
    [later release];
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    failures += probe->failed!=2 || probe->errors;
    [probe release];
    printf("S5LBOX-HLE-OFFLINE-REQUEST %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface UIWebView : UIView
- (void)setDataDetectorTypes:(unsigned)types;
- (unsigned)dataDetectorTypes;
- (void)setDetectsPhoneNumbers:(BOOL)detect;
- (void)setDelegate:(id)delegate;
- (BOOL)isLoading;
- (void)stopLoading;
- (void)loadHTMLString:(id)html baseURL:(id)base;
- (void)loadRequest:(id)request;
- (id)request;
- (UIScrollView *)scrollView;
@end
@interface DocumentProbe : NSObject {
    @public unsigned started,finished,failed,errors;
    BOOL cancel;
}
@end
@implementation DocumentProbe
- (void)webViewDidStartLoad:(UIWebView *)view {
    started++;
    errors += ![view isLoading];
    if (cancel) [view stopLoading];
}
- (void)webViewDidFinishLoad:(UIWebView *)view {
    finished++;
    errors += [view isLoading];
}
- (void)webView:(UIWebView *)view didFailLoadWithError:(id)error {
    failed++;
    errors += [view isLoading] || !error;
}
@end
static unsigned document_smoke(void) {
    unsigned failures=0;
    UIWebView *web=[[UIWebView alloc] initWithFrame:(CGRect){{0,0},{240,60}}];
    [web setDataDetectorTypes:3]; [web setDetectsPhoneNumbers:0];
    failures += [web dataDetectorTypes]!=2;
    // Load a report after the initial blank view has already been drawn.
    // Neither the viewport nor its offset changes during the load.
    CALayer *page=[[web scrollView] layer];
    [page displayIfNeeded];
    failures += [page needsDisplay];
    DocumentProbe *probe=[[DocumentProbe alloc] init];
    [web setDelegate:probe];
    [web loadHTMLString:@"<h1>Results</h1><table><tr><th>Task</th><th>Score</th></tr>"
         "<tr><td>Read &amp; write</td><td>32</td></tr><tr><td>Copy</td><td>64</td></tr></table>"
         "<p>One long line to check the result of changing the viewport width.</p>" baseURL:0];
    UIScrollView *scroll=[web scrollView];
    failures += !scroll || [scroll superview]!=web || ![scroll clipsToBounds];
    float tall=[scroll contentSize].height;
    failures += tall<=100 || [scroll contentSize].width!=240;
    failures += ![page needsDisplay];
    [[scroll layer] displayIfNeeded];
    failures += [page needsDisplay];
    [scroll setContentOffset:(CGPoint){0,37}];
    [[scroll layer] displayIfNeeded];
    failures += [scroll bounds].origin.y!=37;
    [web setFrame:(CGRect){{0,0},{120,60}}];
    failures += [scroll contentSize].width!=120 || [scroll contentSize].height<=tall;
    probe->cancel=1;
    [web loadHTMLString:@"cancel" baseURL:0];
    failures += probe->finished!=1 || [web isLoading] || [scroll contentOffset].y!=37;
    probe->cancel=0;
    id path=[NSTemporaryDirectory() stringByAppendingPathComponent:@"document-fixture.html"];
    NSFileManager *fm=[NSFileManager defaultManager];
    const char body[]="<p>Local file</p>";
    NSData *data=[NSData dataWithBytes:body length:sizeof(body)-1];
    failures += ![fm createFileAtPath:path contents:data attributes:0];
    failures += locale_smoke();
    failures += operation_smoke();
    id url=[NSURL fileURLWithPath:path];
    NSString *fileText=[[NSString alloc] initWithContentsOfURL:url];
    failures += ![fileText isEqualToString:@"<p>Local file</p>"];
    failures += ![[NSString stringWithContentsOfURL:url] isEqualToString:fileText];
    [fileText release];
    id request=[NSURLRequest requestWithURL:url];
    NSMutableURLRequest *edit=[NSMutableURLRequest requestWithURL:url];
    failures += [edit timeoutInterval]!=60 || [edit cachePolicy]!=0 || ![[edit HTTPMethod] isEqualToString:@"GET"];
    [edit setTimeoutInterval:12.25]; [edit setCachePolicy:2];
    failures += [edit timeoutInterval]!=12.25 || [edit cachePolicy]!=2;
    [edit setValue:@"en" forHTTPHeaderField:@"Accept-Language"];
    [edit addValue:@"fr" forHTTPHeaderField:@"ACCEPT-LANGUAGE"];
    failures += ![[edit valueForHTTPHeaderField:@"accept-language"] isEqualToString:@"en,fr"];
    NSDictionary *snapshot=[edit allHTTPHeaderFields];
    [edit setValue:0 forHTTPHeaderField:@"Accept-language"];
    failures += [edit valueForHTTPHeaderField:@"Accept-Language"]!=0;
    failures += ![[snapshot objectForKey:@"Accept-Language"] isEqualToString:@"en,fr"];
    [web loadRequest:request];
    failures += [web request]!=request || [scroll contentOffset].y!=0 || [scroll contentSize].height>=tall;
    failures += ![fm removeItemAtPath:path error:0];
    failures += [NSString stringWithContentsOfURL:url]!=0;
    const unsigned char utf16[]={0xff,0xfe,'A',0,'B',0};
    data=[NSData dataWithBytes:utf16 length:sizeof(utf16)];
    failures += ![fm createFileAtPath:path contents:data attributes:0];
    failures += ![[NSString stringWithContentsOfURL:url] isEqualToString:@"AB"];
    id decodeError=0;
    fileText=[[NSString alloc] initWithContentsOfURL:url encoding:4 error:&decodeError];
    failures += fileText!=0 || [decodeError code]!=261;
    [fileText release];
    failures += ![fm removeItemAtPath:path error:0];
    [web loadRequest:request];
    [web loadRequest:[NSURLRequest requestWithURL:[NSURL URLWithString:@"https://example.invalid/"]]];
    failures += probe->started!=5 || probe->finished!=2 || probe->failed!=2 || probe->errors;
    printf("S5LBOX-HLE-DOCUMENT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    [web setDelegate:0];
    [web release];
    [probe release];
    return failures;
}
static unsigned gradient_smoke(void) {
    unsigned failures=0;
    UIView *view=[[UIView alloc] initWithFrame:(CGRect){{0,0},{64,64}}];
    failures += [view clipsToBounds] || [[view layer] masksToBounds];
    [view setClipsToBounds:1];
    failures += ![[view layer] masksToBounds];
    [[view layer] setMasksToBounds:0];
    failures += [view clipsToBounds];
    [view release];
    UIScrollView *scroll=[[UIScrollView alloc] initWithFrame:(CGRect){{0,0},{320,80}}];
    failures += ![scroll clipsToBounds];
    [scroll release];
    CAGradientLayer *layer=[[CAGradientLayer alloc] init];
    [layer setFrame:(CGRect){{0,0},{4,8}}];
    id red=[[UIColor colorWithRed:1 green:0 blue:0 alpha:1] CGColor];
    id blue=[[UIColor colorWithRed:0 green:0 blue:1 alpha:1] CGColor];
    [layer setColors:[NSArray arrayWithObjects:red,blue,0]];
    [layer setLocations:[NSArray arrayWithObjects:[NSNumber numberWithFloat:0.25f],[NSNumber numberWithFloat:0.75f],0]];
    [layer displayIfNeeded];
    id image=[layer contents];
    failures += [layer contentsScale]!=1 || !image || CGImageGetWidth(image)!=4 || CGImageGetHeight(image)!=8;
    if (image) {
        NSData *data=CGDataProviderCopyData(CGImageGetDataProvider(image));
        const unsigned char *bytes=[data bytes];
        failures += [data length]!=128 || bytes[0]!=255 || bytes[2]!=0 || bytes[124]!=0 || bytes[126]!=255;
        [data release];
    }
    [layer setStartPoint:(CGPoint){1,0.5f}];
    [layer setEndPoint:(CGPoint){0,0.5f}];
    [layer setContentsScale:2];
    [layer displayIfNeeded];
    image=[layer contents];
    failures += [layer contentsScale]!=2 || !image || CGImageGetWidth(image)!=8 || CGImageGetHeight(image)!=16;
    [layer setColors:0]; [layer displayIfNeeded];
    failures += [layer contents]!=0;
    [layer release];
    printf("S5LBOX-HLE-GRADIENT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

@interface NSString (ByteConversion)
- (id)stringByAddingPercentEscapesUsingEncoding:(unsigned)code;
- (id)stringByReplacingPercentEscapesUsingEncoding:(unsigned)code;
- (id)initWithBytesNoCopy:(void *)bytes length:(unsigned)size encoding:(unsigned)encoding freeWhenDone:(BOOL)freeBytes;
- (id)initWithCharactersNoCopy:(unsigned short *)chars length:(unsigned)count freeWhenDone:(BOOL)freeChars;
- (BOOL)getBytes:(void *)buf maxLength:(unsigned)maxLength usedLength:(unsigned *)used
        encoding:(unsigned)encoding options:(unsigned)options range:(NSRange)range
  remainingRange:(NSRange *)remaining;
- (unsigned)lengthOfBytesUsingEncoding:(unsigned)encoding;
- (NSData *)dataUsingEncoding:(unsigned)encoding;
@end
extern id CFStringCreateMutable(void *,int);
extern id CFStringCreateMutableCopy(void *,int,id);
extern void CFStringAppend(id,id);
extern id CFStringCreateWithPascalString(void *,const unsigned char *,unsigned);
extern BOOL CFStringGetPascalString(id,unsigned char *,int,unsigned);
extern int CFStringGetBytes(id,NSRange,unsigned,unsigned char,BOOL,void *,int,int *);

@interface NSMutableString (Replacement)
- (unsigned)replaceOccurrencesOfString:(id)target withString:(id)other options:(unsigned)options range:(NSRange)range;
@end
@interface NSString (RangeSearch)
- (NSRange)rangeOfString:(id)target options:(unsigned)options range:(NSRange)range;
@end
extern id CFURLCreateStringByAddingPercentEscapes(void *,id,id,id,unsigned);
extern id CFURLCreateStringByReplacingPercentEscapes(void *,id,id);
extern id CFURLCreateStringByReplacingPercentEscapesUsingEncoding(void *,id,id,unsigned);
extern id CFURLCopyLastPathComponent(id);
extern id CFURLCreateWithBytes(void *,const char *,int,unsigned,id);
extern id CFURLCreateWithString(void *,id,id);
extern id CFURLGetString(id),CFURLGetBaseURL(id),CFURLCopyAbsoluteURL(id),CFURLCopyScheme(id);
extern BOOL CFURLGetFileSystemRepresentation(id,BOOL,char *,int);
typedef struct {
    int version;
    const void *(*retain)(const void *,const void *);
    void (*release)(const void *,const void *);
    id (*description)(const void *);
    BOOL (*equal)(const void *,const void *);
} ArrayCallbacks;
extern const ArrayCallbacks kCFTypeArrayCallBacks;
extern id CFArrayCreateCopy(void *,id);
extern id CFArrayCreateMutableCopy(void *,int,id);
extern void CFArrayGetValues(id,NSRange,const void **);
extern id CFArrayCreateMutable(void *,int,const ArrayCallbacks *);
extern int CFArrayGetCount(id);
extern const void *CFArrayGetValueAtIndex(id,int);
extern void CFArrayAppendValue(id,const void *);
extern void CFArraySetValueAtIndex(id,int,const void *);
extern void CFArrayRemoveAllValues(id);
static unsigned arrayRetains,arrayReleases;
static const void *retain_slot(const void *allocator,const void *value) {
    (void)allocator; arrayRetains++; return value;
}
static void release_slot(const void *allocator,const void *value) {
    (void)allocator; (void)value; arrayReleases++;
}
typedef struct {
    int version;
    void *info;
    void *(*retain)(void *);
    void (*release)(void *);
    id (*description)(void *);
} ReachContext;
extern id SCNetworkReachabilityCreateWithName(void *,const char *);
extern id SCNetworkReachabilityCreateWithAddress(void *,const void *);
extern BOOL SCNetworkReachabilityGetFlags(id,unsigned *);
extern BOOL SCNetworkReachabilitySetCallback(id,void(*)(id,unsigned,void *),const ReachContext *);
extern BOOL SCNetworkReachabilityScheduleWithRunLoop(id,id,id);
extern BOOL SCNetworkReachabilityUnscheduleFromRunLoop(id,id,id);
extern id CFRunLoopGetCurrent(void);
extern id const kCFRunLoopDefaultMode;
static unsigned reachEvents,reachRetains,reachReleases;
static void *retain_reach(void *info) { reachRetains++; return info; }
static void release_reach(void *info) { if (info==&reachEvents) reachReleases++; }
static void on_reach(id reach,unsigned flags,void *info) {
    if (reach && flags==0 && info==&reachEvents) reachEvents++;
}
static unsigned bridge_smoke(void) {
    unsigned failures=0;
    // A nil first variadic object must not consume a key or invent a nil entry.
    NSDictionary *empty=[NSDictionary dictionaryWithObjectsAndKeys:0];
    failures += [empty count]!=0 || [[NSDictionary dictionaryWithObjectsAndKeys:0,@"ignored",0] count]!=0;
    NSMutableArray *nested=[[NSArray arrayWithObject:@"initial"] mutableCopy];
    NSArray *batch=[NSArray arrayWithObject:nested];
    [batch makeObjectsPerformSelector:@selector(removeAllObjects)];
    failures += [nested count]!=0;
    [batch makeObjectsPerformSelector:@selector(addObject:) withObject:@"next"];
    failures += [nested count]!=1 || ![[nested objectAtIndex:0] isEqualToString:@"next"];
    NSSet *group=[NSSet setWithObject:nested];
    [group makeObjectsPerformSelector:@selector(removeAllObjects)];
    [group makeObjectsPerformSelector:@selector(addObject:) withObject:@"final"];
    failures += [nested count]!=1 || ![[nested objectAtIndex:0] isEqualToString:@"final"];
    [nested release];
    NSMutableString *text=[@"AaABa" mutableCopy];
    CALayer *layer=[[CALayer alloc] init];
    failures += [layer contentsCenter].size.width!=1 || [layer contentsRect].size.height!=1;
    [layer setContentsCenter:(CGRect){{0.25,0.5},{0.5,0.125}}];
    [layer setContentsRect:(CGRect){{0.125,0},{0.25,1}}];
    failures += [layer contentsCenter].size.height!=0.125 || [layer contentsRect].origin.x!=0.125;
    id custom=[[NSObject alloc] init]; unsigned initial=[custom retainCount];
    [layer setValue:custom forKey:@"customValue"];
    failures += [layer valueForKey:@"customValue"]!=custom || [custom retainCount]!=initial+1;
    [layer setValue:0 forKey:@"customValue"];
    failures += [layer valueForKey:@"customValue"]!=0 || [custom retainCount]!=initial;
    [layer setValue:custom forKey:@"customValue"]; [layer release];
    failures += [custom retainCount]!=initial;
    [custom release];
    unsigned replaced=[text replaceOccurrencesOfString:@"a" withString:@"xyz" options:1 range:(NSRange){1,3}];
    failures += replaced!=2 || ![text isEqualToString:@"AxyzxyzBa"];
    failures += [text replaceOccurrencesOfString:@"" withString:@"!" options:0 range:(NSRange){0,1}]!=0;
    [text release];
    text=[@"aAa-X-aaA" mutableCopy];
    NSRange match=[text rangeOfString:@"aa" options:1|4|8 range:(NSRange){2,7}];
    failures += match.location!=7 || match.length!=2;
    replaced=[text replaceOccurrencesOfString:@"aa" withString:@"yz" options:1|4|8 range:(NSRange){0,9}];
    failures += replaced!=1 || ![text isEqualToString:@"aAa-X-ayz"];
    replaced=[text replaceOccurrencesOfString:@"aa" withString:@"Q" options:1|4 range:(NSRange){0,9}];
    failures += replaced!=1 || ![text isEqualToString:@"aQ-X-ayz"];
    [text release];
    NSBundle *main=[NSBundle mainBundle];
    id location=[NSURL fileURLWithPath:[main bundlePath]];
    id ownedBundle=CFBundleCreate(NULL,location);
    failures += ownedBundle!=main || [NSBundle bundleWithURL:location]!=main;
    failures += ![[main pathsForResourcesOfType:@"plist" inDirectory:0] count];
    id firstResource=[main pathForResource:@"" ofType:0];
    failures += !firstResource || [firstResource isEqualToString:[main bundlePath]];
    failures += ![firstResource isEqualToString:[main pathForResource:0 ofType:0]];
    failures += ![[main pathForResource:@"" ofType:@"plist"] isEqualToString:[main pathForResource:0 ofType:@"plist"]];
    failures += ![[main pathForResource:@"Info.plist" ofType:@""] isEqualToString:[main pathForResource:@"Info" ofType:@"plist"]];
    failures += [main pathForResource:@"" ofType:@"__no_such_resource_type__"]!=0;
    failures += [[main pathsForResourcesOfType:@"plist" inDirectory:@".."] count]!=0;
    if (ownedBundle) CFRelease(ownedBundle);
    failures += CFBundleCreate(NULL,[NSURL URLWithString:@"https://example.invalid/Bundle"])!=0;
    id escaped=CFURLCreateStringByAddingPercentEscapes(0,@"x y/#?\u00e9",@"#",@"?",0x08000100);
    failures += ![escaped isEqualToString:@"x%20y/#%3F%C3%A9"];
    id untouched=CFURLCreateStringByReplacingPercentEscapes(0,escaped,0);
    failures += ![untouched isEqualToString:escaped];
    id partial=CFURLCreateStringByReplacingPercentEscapes(0,escaped,@"?");
    failures += ![partial isEqualToString:@"x y/#%3F\u00e9"];
    id decoded=CFURLCreateStringByReplacingPercentEscapesUsingEncoding(0,@"%E9", @"",0x0201);
    failures += ![decoded isEqualToString:@"\u00e9"];
    failures += ![[@"a b" stringByAddingPercentEscapesUsingEncoding:4] isEqualToString:@"a%20b"];
    failures += ![[@"x%20y+" stringByReplacingPercentEscapesUsingEncoding:4] isEqualToString:@"x y+"];
    failures += [@"%zz" stringByReplacingPercentEscapesUsingEncoding:4]!=0;
    CFRelease(escaped); CFRelease(untouched); CFRelease(partial); CFRelease(decoded);
    const char path[]="file://localhost/tmp/hello%20file";
    NSURL *url=CFURLCreateWithBytes(0,path,sizeof(path)-1,0x08000100,0);
    failures += ![url isFileURL] || ![[url path] isEqualToString:@"/tmp/hello file"];
    NSURL *relative=CFURLCreateWithString(0,@"folder/note%23.txt",url);
    failures += CFURLGetBaseURL(relative)!=url || ![CFURLGetString(relative) isEqualToString:@"folder/note%23.txt"];
    char filePath[80]={0};
    failures += !CFURLGetFileSystemRepresentation(relative,1,filePath,sizeof(filePath)) || strcmp(filePath,"/tmp/folder/note#.txt");
    failures += !CFURLGetFileSystemRepresentation(relative,0,filePath,sizeof(filePath)) || strcmp(filePath,"folder/note#.txt");
    failures += CFURLGetFileSystemRepresentation(relative,1,filePath,1);
    failures += CFURLGetFileSystemRepresentation(relative,1,filePath,-1);
    id component=CFURLCopyLastPathComponent(relative);
    failures += ![component isEqualToString:@"note#.txt"];
    CFRelease(component);
    NSURL *absolute=CFURLCopyAbsoluteURL(relative);
    CFRelease(relative);
    failures += CFURLGetBaseURL(absolute)!=0 || ![[absolute path] isEqualToString:@"/tmp/folder/note#.txt"];
    id scheme=CFURLCopyScheme(absolute);
    failures += ![scheme isEqualToString:@"file"];
    CFRelease(scheme); CFRelease(absolute);
    CFRelease(url);
    failures += [NSURL URLWithString:@"file://remote.invalid/tmp/test"]!=0;
    failures += [NSURL URLWithString:@"file:///tmp/%00"]!=0;
    const char remote[]="https://example.invalid/";
    url=CFURLCreateWithBytes(0,remote,sizeof(remote)-1,0x08000100,0);
    failures += [url isFileURL] || ![[url absoluteString] isEqualToString:@"https://example.invalid/"];
    failures += CFURLGetFileSystemRepresentation(url,1,filePath,sizeof(filePath));
    CFRelease(url);
    url=[NSURL URLWithString:@"https://example.invalid:8243/one/two/"];
    relative=CFURLCreateWithString(0,@"../a%20b?a=b#anchor",url);
    failures += ![[relative scheme] isEqualToString:@"https"] || ![[relative host] isEqualToString:@"example.invalid"];
    failures += [[relative port] longLongValue]!=8243 || ![[relative path] isEqualToString:@"/one/a b"];
    failures += ![[relative query] isEqualToString:@"a=b"] || ![[relative fragment] isEqualToString:@"anchor"];
    CFRelease(relative);
    failures += CFURLCreateWithBytes(0,remote,sizeof(remote)-1,0x12345678,0)!=0;
    ArrayCallbacks table=kCFTypeArrayCallBacks;
    id array=CFArrayCreateMutable(0,0,&table);
    id entry=[[NSObject alloc] init]; unsigned refs=[entry retainCount];
    CFArrayAppendValue(array,entry);
    failures += CFArrayGetCount(array)!=1 || [entry retainCount]!=refs+1;
    CFRelease(array); failures += [entry retainCount]!=refs; [entry release];
    arrayRetains=arrayReleases=0;
    table.retain=retain_slot; table.release=release_slot;
    array=CFArrayCreateMutable(0,0,&table);
    memset(&table,0,sizeof(table));
    CFArrayAppendValue(array,&arrayRetains); CFArraySetValueAtIndex(array,0,&arrayReleases);
    failures += arrayRetains!=2 || arrayReleases!=1 || CFArrayGetValueAtIndex(array,0)!=&arrayReleases;
    CFArrayRemoveAllValues(array); CFArrayAppendValue(array,&arrayRetains);
    CFArrayAppendValue(array,&arrayReleases);
    id snapshot=CFArrayCreateCopy(NULL,array);
    CFRelease(array); failures += arrayRetains!=6 || arrayReleases!=4;
    id mutable=CFArrayCreateMutableCopy(NULL,0,snapshot);
    CFArrayRemoveAllValues(mutable);
    const void *values[2]={0,&arrayRetains};
    CFArrayGetValues(snapshot,(NSRange){1,1},values);
    failures += values[0]!=&arrayReleases || values[1]!=&arrayRetains;
    failures += CFArrayGetCount(snapshot)!=2 || CFArrayGetCount(mutable)!=0;
    CFRelease(snapshot); CFRelease(mutable);
    failures += arrayRetains!=8 || arrayReleases!=8;
    reachEvents=reachRetains=reachReleases=0;
    unsigned char address[28]={28,30};
    unsigned addressFlags=1;
    id route=SCNetworkReachabilityCreateWithAddress(0,address);
    failures += !route || !SCNetworkReachabilityGetFlags(route,&addressFlags) || addressFlags!=0;
    if (route) CFRelease(route);
    address[0]=0; address[1]=2;
    route=SCNetworkReachabilityCreateWithAddress(0,address);
    failures += !route || !SCNetworkReachabilityGetFlags(route,&addressFlags) || addressFlags!=0;
    if (route) CFRelease(route);
    address[0]=3;
    failures += SCNetworkReachabilityCreateWithAddress(0,address)!=0;
    failures += SCNetworkReachabilityCreateWithAddress(0,0)!=0;
    id reach=SCNetworkReachabilityCreateWithName(0,"fixture.invalid");
    ReachContext context={0,&reachEvents,retain_reach,release_reach,0};
    unsigned flags=1;
    failures += !SCNetworkReachabilityGetFlags(reach,&flags) || flags!=0;
    failures += !SCNetworkReachabilitySetCallback(reach,on_reach,&context);
    id loop=CFRunLoopGetCurrent();
    failures += !SCNetworkReachabilityScheduleWithRunLoop(reach,loop,kCFRunLoopDefaultMode);
    failures += !SCNetworkReachabilityUnscheduleFromRunLoop(reach,loop,kCFRunLoopDefaultMode);
    failures += !SCNetworkReachabilityScheduleWithRunLoop(reach,loop,kCFRunLoopDefaultMode);
    failures += reachEvents!=0;
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    failures += reachEvents!=1;
    failures += !SCNetworkReachabilityUnscheduleFromRunLoop(reach,loop,kCFRunLoopDefaultMode);
    failures += !SCNetworkReachabilitySetCallback(reach,0,0);
    failures += reachRetains!=1 || reachReleases!=1;
    CFRelease(reach);
    printf("S5LBOX-HLE-BRIDGE %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

static unsigned byte_conversion_smoke(void) {
    unsigned failures=bridge_smoke(),used=0;
    NSString *s=[NSString stringWithUTF8String:"X\xc3\xa9\xf0\x9f\x9a\x80Z"];
    unsigned char buf[12]; memset(buf,0x55,sizeof(buf));
    NSRange all={1,4},remaining={0,0};
    failures += [s lengthOfBytesUsingEncoding:4]!=8;
    failures += ![s getBytes:buf maxLength:5 usedLength:&used encoding:4 options:0
                       range:all remainingRange:&remaining];
    failures += used!=2 || remaining.location!=2 || remaining.length!=3 ||
                buf[0]!=0xc3 || buf[1]!=0xa9 || buf[2]!=0x55;
    failures += [s getBytes:buf maxLength:3 usedLength:&used encoding:4 options:0
                      range:remaining remainingRange:NULL] || used;
    failures += ![s getBytes:NULL maxLength:0 usedLength:&used encoding:4 options:0
                       range:remaining remainingRange:&remaining];
    failures += used!=5 || remaining.location!=5 || remaining.length!=0;
    failures += ![@"abc" getBytes:buf maxLength:3 usedLength:NULL encoding:4 options:0
                            range:((NSRange){0,3}) remainingRange:NULL];
    failures += memcmp(buf,"abc",3)!=0 || buf[3]!=0x55;
    id slot=CFStringCreateMutableCopy(NULL,50,@"Empty");
    CFStringAppend(slot,@" 1");
    failures += ![slot isEqualToString:@"Empty 1"];
    id slotCopy=CFStringCreateMutableCopy(NULL,0,slot);
    [slot appendString:@"!"];
    failures += ![slotCopy isEqualToString:@"Empty 1"] || ![slot isEqualToString:@"Empty 1!"];
    CFRelease(slot); CFRelease(slotCopy);
    id fixed=CFStringCreateMutable(NULL,3);
    CFStringAppend(fixed,@"a");
    [fixed appendString:@"\U0001f680"];
    failures += [fixed length]!=3;
    CFRelease(fixed);
    unsigned char pascal[]={0xff,0xff,0xff,0xff,0xff};
    failures += CFStringGetPascalString(@"a\u00e9",pascal,3,0x08000100);
    failures += !CFStringGetPascalString(@"a\u00e9",pascal,4,0x08000100);
    failures += memcmp(pascal,"\003a\xc3\xa9\xff",5)!=0;
    id decodedPascal=CFStringCreateWithPascalString(NULL,pascal,0x08000100);
    failures += ![decodedPascal isEqualToString:@"a\u00e9"];
    CFRelease(decodedPascal);
    int cfUsed=0;
    failures += CFStringGetBytes(s,all,0x08000100,0,0,buf,6,&cfUsed)!=3 || cfUsed!=6;
    failures += memcmp(buf,"\xc3\xa9\xf0\x9f\x9a\x80",6)!=0 || buf[6]!=0x55;
    failures += CFStringGetBytes(s,all,0x08000100,0,0,NULL,0,&cfUsed)!=4 || cfUsed!=7;
    NSData *data=[s dataUsingEncoding:4];
    failures += [data length]!=8 || memcmp([data bytes],"X\xc3\xa9\xf0\x9f\x9a\x80Z",8)!=0;
    failures += [s dataUsingEncoding:1]!=0;
    unsigned short pair[]={'a',0x00e9};
    NSString *borrowed=[[NSString alloc] initWithCharactersNoCopy:pair length:2 freeWhenDone:0];
    failures += ![borrowed isEqualToString:@"a\u00e9"];
    [borrowed release];
    void *owned=malloc(3);
    memcpy(owned,"a\xc3\xa9",3);
    NSString *copy=[[NSString alloc] initWithBytesNoCopy:owned length:3 encoding:4 freeWhenDone:1];
    failures += ![copy isEqualToString:@"a\u00e9"];
    [copy release];
    unsigned char *bad=malloc(1); *bad=0xff;
    failures += [[NSString alloc] initWithBytesNoCopy:bad length:1 encoding:4 freeWhenDone:1]!=0;
    return failures;
}

@interface NSNumberFormatter : NSObject
- (void)setLocale:(id)locale;
- (void)setNumberStyle:(unsigned)style;
- (void)setGroupingSeparator:(id)separator;
- (void)setGroupingSize:(unsigned)size;
- (void)setUsesGroupingSeparator:(BOOL)use;
- (void)setMaximumFractionDigits:(unsigned)digits;
- (id)stringFromNumber:(id)number;
- (id)numberFromString:(id)string;
@end
extern id NSLocaleCurrencyCode,NSLocaleCurrencySymbol;
extern id kCFNumberFormatterDecimalSeparator,kCFNumberFormatterGroupingSeparator;
extern id CFNumberFormatterCreate(void *,id,int);
extern id CFNumberFormatterCopyProperty(id,id);
extern void CFNumberFormatterSetProperty(id,id,id);
extern void CFNumberFormatterSetFormat(id,id);
extern id CFNumberFormatterGetFormat(id);
extern id CFNumberFormatterCreateStringWithValue(void *,id,int,const void *);
extern id CFNumberFormatterCreateNumberFromString(void *,id,id,NSRange *,unsigned);
extern BOOL CFNumberFormatterGetValueFromString(id,id,NSRange *,int,void *);
@interface NSDecimalNumber : NSNumber
+ (id)decimalNumberWithString:(id)text;
+ (id)decimalNumberWithString:(id)text locale:(id)locale;
+ (id)decimalNumberWithDecimal:(NSDecimal)value;
+ (id)zero;
+ (id)one;
- (id)initWithString:(id)text;
- (id)decimalNumberByAdding:(id)other;
- (id)decimalNumberByDividingBy:(id)other;
- (id)decimalNumberByRoundingAccordingToBehavior:(id)behavior;
- (int)compare:(id)other;
- (id)descriptionWithLocale:(id)locale;
@end
@interface NSDecimalNumberHandler : NSObject
+ (id)decimalNumberHandlerWithRoundingMode:(unsigned)mode scale:(short)scale
    raiseOnExactness:(BOOL)exact raiseOnOverflow:(BOOL)overflow
    raiseOnUnderflow:(BOOL)underflow raiseOnDivideByZero:(BOOL)zero;
@end
extern double nearbyint(double);
extern float nearbyintf(float);
extern long long llrint(double);
extern int fegetround(void);
extern int fesetround(int);
static unsigned keyframe_smoke(void) {
    unsigned failures=0;
    id one=[NSNumber numberWithFloat:1.0f], peak=[NSNumber numberWithFloat:2.0f];
    NSArray *values=[NSArray arrayWithObjects:one,peak,one,(id)0];
    NSArray *times=[NSArray arrayWithObjects:[NSNumber numberWithInt:0],[NSNumber numberWithFloat:0.25f],one,(id)0];
    id linear=[CAMediaTimingFunction functionWithControlPoints:0 :0 :1 :1];
    CAKeyframeAnimation *anim=[CAKeyframeAnimation animationWithKeyPath:@"transform.scale"];
    failures += ![[anim calculationMode] isEqualToString:kCAAnimationLinear];
    [anim setValues:values]; [anim setKeyTimes:times];
    [anim setTimingFunctions:[NSArray arrayWithObjects:linear,linear,(id)0]];
    [anim setDuration:2.0];
    CALayer *layer=[[CALayer alloc] init];
    [layer addAnimation:anim forKey:@"pulse"];
    CAKeyframeAnimation *copy=[layer animationForKey:@"pulse"];
    [anim setValues:0]; [anim setKeyTimes:0]; [anim setTimingFunctions:0];
    [anim setCalculationMode:kCAAnimationDiscrete];
    failures += copy==anim || ![[copy keyPath] isEqualToString:@"transform.scale"];
    failures += [[copy values] count]!=3 || [[copy values] objectAtIndex:1]!=peak;
    failures += [[copy keyTimes] count]!=3 || [[copy timingFunctions] count]!=2;
    failures += ![[copy calculationMode] isEqualToString:kCAAnimationLinear];
    failures += ![[anim calculationMode] isEqualToString:kCAAnimationDiscrete];
    [layer removeAllAnimations]; [layer release];
    return failures;
}

extern long double floorl(long double);
extern long double hypotl(long double,long double);
extern long double remainderl(long double,long double);
extern long double tgammal(long double);
static unsigned rounding_smoke(void) {
    unsigned failures=0;
    int saved=fegetround();
    // Call the imported functions even when Clang can fold the operands.
    long double (*volatile down)(long double)=floorl;
    long double (*volatile triangle)(long double,long double)=hypotl;
    long double (*volatile rem)(long double,long double)=remainderl;
    long double (*volatile gammaValue)(long double)=tgammal;
    failures += down(-1.25L)!=-2 || triangle(3,4)!=5 || rem(7,2)!=-1 || gammaValue(5)!=24;
    double (*volatile rounded)(double)=nearbyint;
    float (*volatile roundedFloat)(float)=nearbyintf;
    long long (*volatile wide)(double)=llrint;
    failures += fesetround(0)!=0 || rounded(2.5)!=2 || roundedFloat(-3.5f)!=-4;
    failures += fesetround(0x400000)!=0 || rounded(2.1)!=3 || roundedFloat(-2.9f)!=-2;
    failures += fesetround(0x800000)!=0 || rounded(2.9)!=2 || roundedFloat(-2.1f)!=-3;
    failures += fesetround(0xc00000)!=0 || rounded(-2.9)!=-2 || wide(5000000000.9)!=5000000000LL;
    failures += fesetround(7)==0 || fegetround()!=0xc00000;
    failures += fesetround(saved)!=0;
    return failures;
}

static unsigned decimal_smoke(void) {
    unsigned failures=0;
    failures += [@" \t-9000000000.25" longLongValue]!=-9000000000LL;
    failures += [@"+9000000000pts" longLongValue]!=9000000000LL;
    failures += [@"-9223372036854775809" longLongValue]!=(-9223372036854775807LL-1);
    failures += [@"9223372036854775808" longLongValue]!=9223372036854775807LL;
    failures += [@"no score" longLongValue]!=0 || [@"14-2" intValue]!=14;
    failures += [@"+9000000000" intValue]!=2147483647;
    id comma=[NSDictionary dictionaryWithObject:@"," forKey:@"NSLocaleDecimalSeparator"];
    NSDecimalNumber *a=[[NSDecimalNumber alloc] initWithString:@"0.1"];
    NSDecimalNumber *b=[NSDecimalNumber decimalNumberWithString:@"0,2" locale:comma];
    id sum=[a decimalNumberByAdding:b];
    failures += ![[sum stringValue] isEqualToString:@"0.3"];
    failures += ![[sum descriptionWithLocale:comma] isEqualToString:@"0,3"];
    NSDecimal words=[@"-123.45" decimalValue];
    failures += words.w[0]!=0x31fe || words.w[1]!=12345 || words.w[2] || words.w[3] || words.w[4];
    id negative=[NSDecimalNumber decimalNumberWithDecimal:words];
    failures += [[negative stringValue] isEqualToString:@"-123.45"]!=1;
    id large=[NSDecimalNumber decimalNumberWithString:@"12345678901234567890123456789012345678"];
    id copy=[NSDecimalNumber decimalNumberWithDecimal:[large decimalValue]];
    failures += ![[copy stringValue] isEqualToString:@"12345678901234567890123456789012345678"];
    failures += [large compare:[large decimalNumberByAdding:[NSDecimalNumber one]]]!=-1;
    id two=[NSDecimalNumber decimalNumberWithDecimal:[[NSNumber numberWithInt:2] decimalValue]];
    id half=[[NSDecimalNumber one] decimalNumberByDividingBy:two];
    failures += [half doubleValue]!=0.5 || [b compare:a]!=1;
    id handler=[NSDecimalNumberHandler decimalNumberHandlerWithRoundingMode:3 scale:1
        raiseOnExactness:0 raiseOnOverflow:0 raiseOnUnderflow:0 raiseOnDivideByZero:0];
    id value=[NSDecimalNumber decimalNumberWithString:@"2.25"];
    failures += ![[[value decimalNumberByRoundingAccordingToBehavior:handler] stringValue] isEqualToString:@"2.2"];
    failures += ![[[a decimalNumberByDividingBy:[NSDecimalNumber zero]] stringValue] isEqualToString:@"NaN"];
    [a release];
    return failures;
}

static unsigned number_formatter_smoke(void) {
    unsigned failures=0;
    id locale=CFLocaleCreate(NULL,@"de_DE");
    failures += ![[locale objectForKey:NSLocaleCurrencyCode] isEqualToString:@"EUR"];
    failures += ![[locale objectForKey:NSLocaleCurrencySymbol] isEqualToString:@"\u20ac"];
    NSNumberFormatter *ns=[[NSNumberFormatter alloc] init];
    [ns setNumberStyle:1];
    [ns setLocale:locale];
    [ns setMaximumFractionDigits:2];
    failures += ![[ns stringFromNumber:[NSNumber numberWithDouble:1234.375]] isEqualToString:@"1.234,38"];
    failures += [[ns numberFromString:@"1.234,25"] doubleValue]!=1234.25;
    failures += [ns numberFromString:@"1.234,25x"]!=0 || [ns numberFromString:@""]!=0;
    [ns setGroupingSeparator:@" "];
    [ns setGroupingSize:3];
    [ns setUsesGroupingSeparator:1];
    id big=[NSNumber numberWithUnsignedLongLong:18446744073709551615ULL];
    failures += ![[ns stringFromNumber:big] isEqualToString:@"18 446 744 073 709 551 615"];
    failures += [[ns numberFromString:[ns stringFromNumber:big]] unsignedLongLongValue]!=18446744073709551615ULL;
    [ns release];

    id cf=CFNumberFormatterCreate(NULL,locale,1);
    CFRelease(locale);
    id separator=CFNumberFormatterCopyProperty(cf,kCFNumberFormatterDecimalSeparator);
    failures += ![separator isEqualToString:@","];
    CFRelease(separator);
    CFNumberFormatterSetProperty(cf,kCFNumberFormatterGroupingSeparator,@"_");
    CFNumberFormatterSetFormat(cf,@"#,##0.00;(#,##0.00)");
    failures += ![CFNumberFormatterGetFormat(cf) isEqualToString:@"#,##0.00;(#,##0.00)"];
    double real=-12345.5;
    id text=CFNumberFormatterCreateStringWithValue(NULL,cf,13,&real);
    failures += ![text isEqualToString:@"(12_345,50)"];
    CFRelease(text);
    NSRange range={2,11};
    real=0;
    failures += !CFNumberFormatterGetValueFromString(cf,@"\U0001F4D0(12_345,50)kg",&range,6,&real);
    failures += range.location!=2 || range.length!=11 || real!=-12345.5;
    range=(NSRange){2,6};
    int integer=0;
    failures += !CFNumberFormatterGetValueFromString(cf,@"xx124,56",&range,15,&integer);
    failures += range.length!=3 || integer!=124;
    range=(NSRange){0,3};
    failures += CFNumberFormatterGetValueFromString(cf,@"abc",&range,3,&integer);
    failures += integer!=124 || range.length!=0;
    range=(NSRange){12,1};
    failures += CFNumberFormatterGetValueFromString(cf,@"abc",&range,3,&integer);
    failures += integer!=124;
    long long precise=0;
    failures += !CFNumberFormatterGetValueFromString(cf,@"9007199254740993",NULL,4,&precise);
    failures += precise!=9007199254740993LL;
    id parsed=CFNumberFormatterCreateNumberFromString(NULL,cf,@"123,75",NULL,0);
    failures += [parsed doubleValue]!=123.75;
    if (parsed) CFRelease(parsed);
    CFRelease(cf);
    printf("S5LBOX-HLE-NUMBER-FORMAT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

extern void UIGraphicsBeginImageContext(CGSize);
extern void UIGraphicsBeginImageContextWithOptions(CGSize,BOOL,float);
extern void *UIGraphicsGetCurrentContext(void);
extern UIImage *UIGraphicsGetImageFromCurrentImageContext(void);
extern void UIRectFrame(CGRect);
extern void UIRectFrameUsingBlendMode(CGRect,int);
extern void UIRectFill(CGRect);
extern void UIRectFillUsingBlendMode(CGRect,int);
extern void UIRectClip(CGRect);
static unsigned ui_rect_smoke(void) {
    unsigned char pixels[5*5*4];
    unsigned failures=0;
    memset(pixels,0,sizeof(pixels));
    void *space=CGColorSpaceCreateDeviceRGB();
    void *context=CGBitmapContextCreate(pixels,5,5,8,20,space,1);
    UIGraphicsPushContext(context);
    CGRect rect={{0,0},{5,5}};
    CGContextSetRGBFillColor(context,1,0,0,1);
    CGContextSetRGBStrokeColor(context,0,0,1,1);
    UIRectFill(rect); UIRectFrame(rect);
    for (int i=0;i<25;i++) {
        int edge=i<5 || i>=20 || i%5==0 || i%5==4;
        failures += pixels[4*i+(edge?2:0)]!=255 || pixels[4*i+3]!=255;
    }
    UIRectFrameUsingBlendMode(rect,0);
    failures += pixels[0]!=255 || pixels[2]!=0;
    UIRectClip((CGRect){{2,2},{1,1}});
    CGContextSetRGBFillColor(context,0,1,0,1);
    UIRectFillUsingBlendMode(rect,17);
    for (int i=0;i<25;i++) failures += pixels[4*i+1]!=(i==12?255:0);
    UIGraphicsPopContext(); CGContextRelease(context); CGColorSpaceRelease(space);
    printf("S5LBOX-HLE-UI-RECT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
extern void UIGraphicsEndImageContext(void);

static unsigned image_context_smoke(void) {
    unsigned failures=0;
    void *initial=UIGraphicsGetCurrentContext();
    failures += ui_rect_smoke();
    UIGraphicsBeginImageContext((CGSize){1,2});
    void *outer=UIGraphicsGetCurrentContext();
    if (!outer) { UIGraphicsEndImageContext(); return 1; }
    CGRect top={{0,0},{1,1}}, bottom={{0,1},{1,1}};
    UIColor *red=[UIColor colorWithRed:1 green:0 blue:0 alpha:1];
    UIColor *blue=[UIColor colorWithRed:0 green:0 blue:1 alpha:1];
    [red set];
    CGContextFillRect(outer,top);
    UIImage *first=UIGraphicsGetImageFromCurrentImageContext();
    [blue setFill];
    CGContextFillRect(outer,bottom);
    UIImage *pair=UIGraphicsGetImageFromCurrentImageContext();
    ForwardingProbe *forwarder=[[ForwardingProbe alloc] init];
    forwarder->destination=(InvocationProbe *)pair;
    NSMethodSignature *imageSig=[pair methodSignatureForSelector:@selector(CGImage)];
    failures+=!imageSig || [imageSig methodReturnLength]!=4 || [imageSig frameLength]!=8;
    void *forwardedImage=[(UIImage *)forwarder CGImage];
    failures+=forwardedImage!=[pair CGImage] || forwarder->forwards!=1;
    failures+=[(UIImage *)forwarder scale]!=1 || forwarder->forwards!=2;
    [forwarder release];
    failures += !pair || !first || [pair scale]!=1;
    UIImageView *animation=[[UIImageView alloc] initWithImage:pair];
    [animation setAnimationImages:[NSArray arrayWithObjects:first,pair,0]];
    [animation setAnimationRepeatCount:2];
    failures += [animation animationRepeatCount]!=2 || [animation isAnimating];
    [animation startAnimating]; [animation startAnimating];
    failures += ![animation isAnimating] || [animation image]!=pair;
    [animation stopAnimating];
    failures += [animation isAnimating] || [animation image]!=pair;
    [animation startAnimating]; [animation setAnimationImages:0];
    failures += [animation isAnimating];
    [animation release];
    if (first) {
        NSData *data=CGDataProviderCopyData(CGImageGetDataProvider([first CGImage]));
        unsigned char expected[]={255,0,0,255, 0,0,0,0};
        failures += [data length]!=8 || memcmp([data bytes],expected,8);
        [data release];
    }
    UIGraphicsBeginImageContext((CGSize){0,1});
    failures += UIGraphicsGetCurrentContext()!=0 || UIGraphicsGetImageFromCurrentImageContext()!=0;
    UIGraphicsEndImageContext();
    failures += UIGraphicsGetCurrentContext()!=outer;

    UIGraphicsBeginImageContext((CGSize){3,2});
    [pair drawInRect:(CGRect){{0,0},{1,2}} blendMode:17 alpha:0.5f];
    [pair drawAtPoint:(CGPoint){1,0} blendMode:0 alpha:0.25f];
    [pair drawAtPoint:(CGPoint){2,0}];
    UIImage *blended=UIGraphicsGetImageFromCurrentImageContext();
    UIGraphicsEndImageContext();
    failures += !blended;
    if (blended) {
        NSData *data=CGDataProviderCopyData(CGImageGetDataProvider([blended CGImage]));
        const unsigned char *p=[data bytes];
        failures += [data length]!=24 || p[3]<127 || p[3]>128 || p[7]<63 || p[7]>64 ||
                    p[11]!=255 || p[15]!=p[3] || p[19]!=p[7] || p[23]!=255 || p[8]!=255 || p[22]!=255;
        [data release];
    }
    UIGraphicsBeginImageContextWithOptions((CGSize){1,2},0,2);
    void *inner=UIGraphicsGetCurrentContext();
    failures += !inner || inner==outer;
    [pair drawAtPoint:(CGPoint){0,0}];
    UIImage *doubled=UIGraphicsGetImageFromCurrentImageContext();
    UIGraphicsEndImageContext();
    failures += !doubled || [doubled scale]!=2 || [doubled size].width!=1 || [doubled size].height!=2;
    failures += UIGraphicsGetCurrentContext()!=outer;
    if (doubled) {
        void *cg=[doubled CGImage];
        failures += CGImageGetWidth(cg)!=2 || CGImageGetHeight(cg)!=4;
        NSData *data=CGDataProviderCopyData(CGImageGetDataProvider(cg));
        unsigned char expected[]={255,0,0,255, 255,0,0,255, 255,0,0,255, 255,0,0,255,
                                  0,0,255,255, 0,0,255,255, 0,0,255,255, 0,0,255,255};
        failures += [data length]!=32 || memcmp([data bytes],expected,32);
        [data release];
    }
    UIGraphicsPushContext(outer);
    failures += UIGraphicsGetImageFromCurrentImageContext()!=0;
    UIGraphicsEndImageContext();
    UIGraphicsPopContext();
    failures += UIGraphicsGetCurrentContext()!=outer;
    UIGraphicsEndImageContext();
    failures += UIGraphicsGetCurrentContext()!=initial;

    UIGraphicsBeginImageContextWithOptions((CGSize){4,3},1,0);
    void *opaque=UIGraphicsGetCurrentContext();
    [red set];
    [blue setStroke];
    CGContextFillRect(opaque,top);
    CGContextSetShouldAntialias(opaque,0);
    CGContextSetLineWidth(opaque,1);
    CGContextMoveToPoint(opaque,0,1.5f);
    CGContextAddLineToPoint(opaque,4,1.5f);
    CGContextStrokePath(opaque);
    UIImage *lines=UIGraphicsGetImageFromCurrentImageContext();
    UIGraphicsEndImageContext();
    failures += !lines || [lines scale]!=1 || UIGraphicsGetCurrentContext()!=initial;
    if (lines) {
        NSData *data=CGDataProviderCopyData(CGImageGetDataProvider([lines CGImage]));
        const unsigned char *p=[data bytes];
        failures += [data length]!=48 || p[0]!=255 || p[2] || p[16] || p[18]!=255 || p[47]!=255;
        [data release];
    }
    printf("S5LBOX-HLE-IMAGE-CONTEXT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

extern void *CGImageMaskCreate(unsigned,unsigned,unsigned,unsigned,unsigned,void *,const float *,BOOL);
extern void *CGImageCreateWithMask(void *,void *);
extern BOOL CGImageIsMask(void *);
extern unsigned CGLayerGetTypeID(void);
extern unsigned CGImageGetTypeID(void);
extern unsigned CGFunctionGetTypeID(void);
extern unsigned CGShadingGetTypeID(void);
extern void *CGLayerCreateWithContext(void *, CGSize, void *);
extern void *CGLayerGetContext(void *);
extern CGSize CGLayerGetSize(void *);
extern void *CGLayerRetain(void *);
extern void CGLayerRelease(void *);
extern void CGContextDrawLayerInRect(void *,CGRect,void *);
extern void CGContextDrawLayerAtPoint(void *,CGPoint,void *);
typedef struct {
    unsigned version;
    void (*evaluate)(void *, const float *, float *);
    void (*releaseInfo)(void *);
} FunctionCallbacks;
extern void *CGFunctionCreate(void *,unsigned,const float *,unsigned,const float *,const FunctionCallbacks *);
extern void CGFunctionRelease(void *);
extern void *CGShadingCreateAxial(void *,CGPoint,CGPoint,void *,BOOL,BOOL);
extern void CGShadingRelease(void *);
extern void CGContextDrawShading(void *,void *);
static void shade_color(void *info, const float *in, float *out) {
    ++((unsigned *)info)[0];
    out[0]=*in; out[1]=0; out[2]=1-*in; out[3]=1;
}
static void shade_release(void *info) { ++((unsigned *)info)[1]; }
static unsigned shading_smoke(void) {
    unsigned state[2]={0}, failures=0;
    FunctionCallbacks callbacks={0,shade_color,shade_release};
    const float range[]={0,0.5f,0,1,0,1,0,1};
    unsigned char pixels[16]={0};
    void *rgb=CGColorSpaceCreateDeviceRGB();
    void *dst=CGBitmapContextCreate(pixels,4,1,8,16,rgb,1);
    void *fn=CGFunctionCreate(state,1,0,4,range,&callbacks);
    void *sh=CGShadingCreateAxial(rgb,(CGPoint){1,0},(CGPoint){3,0},fn,0,1);
    failures+=!fn || CFGetTypeID((id)fn)!=CGFunctionGetTypeID();
    failures+=!sh || CFGetTypeID((id)sh)!=CGShadingGetTypeID();
    CGColorSpaceRelease(rgb);
    CGFunctionRelease(fn);
    failures+=!dst || !fn || !sh || state[1]!=0;
    CGContextDrawShading(dst,sh);
    failures+=state[0]==0 || state[1]!=0 || pixels[3]!=0 || pixels[7]!=255;
    failures+=pixels[4]<62 || pixels[4]>65 || pixels[6]<190 || pixels[6]>193;
    failures+=pixels[8]<126 || pixels[8]>129 || pixels[14]!=0 || pixels[15]!=255;
    CGShadingRelease(sh);
    CGContextRelease(dst);
    failures+=state[1]!=1;
    printf("S5LBOX-HLE-SHADING %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned layer_bitmap_smoke(void) {
    unsigned char pixels[16]={0};
    unsigned failures=0;
    void *space=CGColorSpaceCreateDeviceRGB();
    void *dst=CGBitmapContextCreate(pixels,2,2,8,8,space,1);
    CGColorSpaceRelease(space);
    if (!dst) return 1;
    failures+=CGLayerCreateWithContext(dst,(CGSize){0,1},0)!=0;
    void *layer=CGLayerCreateWithContext(dst,(CGSize){1,1},0);
    if (!layer) { CGContextRelease(dst); return failures+1; }
    CGSize size=CGLayerGetSize(layer);
    failures+=CFGetTypeID((id)layer)!=CGLayerGetTypeID() || CGLayerGetTypeID()==CGImageGetTypeID();
    void *snapshot=CGBitmapContextCreateImage(dst);
    failures+=!snapshot || CFGetTypeID((id)snapshot)!=CGImageGetTypeID();
    CGImageRelease(snapshot);
    failures+=size.width!=1 || size.height!=1 || CGLayerRetain(layer)!=layer;
    CGLayerRelease(layer);
    void *drawing=CGLayerGetContext(layer);
    failures+=!drawing || drawing==dst || CGLayerGetContext(layer)!=drawing;
    CGContextSetRGBFillColor(drawing,1,0,0,1);
    CGContextFillRect(drawing,(CGRect){{0,0},{1,1}});
    CGContextDrawLayerInRect(dst,(CGRect){{0,0},{2,2}},layer);
    for (int i=0;i<4;i++) failures+=pixels[4*i]!=255 || pixels[4*i+3]!=255;
    CGContextSetRGBFillColor(drawing,0,1,0,1);
    CGContextFillRect(drawing,(CGRect){{0,0},{1,1}});
    CGContextDrawLayerAtPoint(dst,(CGPoint){1,0},layer);
    unsigned green=0,red=0;
    for (int i=0;i<4;i++) {
        green+=pixels[4*i+1]==255;
        red+=pixels[4*i]==255;
    }
    failures+=green!=1 || red!=3;
    CGLayerRelease(layer); CGContextRelease(dst);
    printf("S5LBOX-HLE-LAYER %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned bitmap_format_smoke(void) {
    unsigned failures=0;
    failures+=layer_bitmap_smoke()+shading_smoke();
    // BGRA pixels with four bytes of row padding. Snapshots are independent
    // of later writes to the caller-owned buffer.
    unsigned char pixels[16]={20,10,5,64, 1,2,3,4, 35,25,15,255, 5,6,7,8};
    void *rgb=CGColorSpaceCreateDeviceRGB();
    void *ctx=CGBitmapContextCreate(pixels,1,2,8,8,rgb,0x2002);
    void *image=CGBitmapContextCreateImage(ctx);
    pixels[2]=50;
    failures += !ctx || !image || CGImageIsMask(image);
    if (image) {
        unsigned char expected[]={5,10,20,64,15,25,35,255};
        NSData *data=CGDataProviderCopyData(CGImageGetDataProvider(image));
        failures += [data length]!=8 || memcmp([data bytes],expected,8);
        [data release];
        ProviderState state={0}; state.available=16;
        DirectCallbacks cb={0,provider_pointer,provider_release_pointer,provider_read,provider_release_info};
        void *provider=CGDataProviderCreateDirect(&state,16,&cb);
        // The first two samples are ASCII '0' and '1'.
        void *mask=CGImageMaskCreate(1,2,8,8,1,provider,0,0);
        float range[2]={1,0};
        void *inverse=CGImageMaskCreate(1,2,8,8,1,provider,range,0);
        range[0]=0;
        const float *copyRange=CGImageGetDecode(inverse);
        failures+=CGImageGetDecode(mask)!=0 || !copyRange || copyRange[0]!=1 || copyRange[1]!=0;
        CGImageRelease(inverse);
        unsigned char masked[3][4][4]={0};
        void *dest=CGBitmapContextCreate(masked,4,3,8,16,rgb,1);
        // New contexts draw with opaque black. Clearing pixels leaves the
        // current color untouched, as does restoring a saved graphics state.
        CGRect probe={{3,0},{1,1}};
        const unsigned char black[4]={0,0,0,255};
        CGContextFillRect(dest,probe);
        failures+=memcmp(masked[2][3],black,4)!=0;
        CGContextClearRect(dest,probe);
        failures+=masked[2][3][3]!=0;
        CGContextSaveGState(dest);
        CGContextTranslateCTM(dest,1,0);
        CGContextClipToMask(dest,(CGRect){{0,0},{2,2}},mask);
        CGContextSetRGBFillColor(dest,1,1,1,1);
        CGContextFillRect(dest,(CGRect){{-1,0},{4,3}});
        failures+=masked[1][1][3]!=207 || masked[2][2][3]!=206 || masked[0][1][3] || masked[1][3][3];
        CGContextRestoreGState(dest);
        CGContextFillRect(dest,probe);
        failures+=memcmp(masked[2][3],black,4)!=0;
        CGContextRelease(dest);
        CGDataProviderRelease(provider);
        failures += !mask || !CGImageIsMask(mask);
        failures += CGImageGetColorSpace(mask)!=0 || !CGImageGetColorSpace(image);
        failures += CGImageGetColorSpace(image)!=CGImageGetColorSpace(image);
        void *copy=CGImageCreateCopyWithColorSpace(image,rgb);
        failures += !copy || CGImageGetColorSpace(copy)!=rgb;
        CGImageRelease(copy);
        void *crop=CGImageCreateWithImageInRect(mask,(CGRect){{0,1},{1,1}});
        failures += !crop || !CGImageIsMask(crop) || CGImageGetColorSpace(crop)!=0;
        CGImageRelease(crop);
        crop=CGImageCreateWithImageInRect(image,(CGRect){{5,5},{1,1}});
        failures += crop!=0;
        CGImageRelease(crop);
        void *combined=CGImageCreateWithMask(image,mask);
        CGImageRelease(mask);
        if (combined) {
            data=CGDataProviderCopyData(CGImageGetDataProvider(combined));
            const unsigned char *bytes=[data bytes];
            failures += [data length]!=8 || bytes[3]!=52 || bytes[7]!=206;
            [data release];
            CGImageRelease(combined);
        } else { failures++; }
        CGImageRelease(image);
    }
    CGContextRelease(ctx);
    CGColorSpaceRelease(rgb);
    printf("S5LBOX-HLE-BITMAP-FORMAT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
extern id NSUserDefaultsDidChangeNotification;
@interface NSNotificationCenter : NSObject
+ (id)defaultCenter;
- (void)addObserver:(id)target selector:(SEL)selector name:(id)name object:(id)object;
- (void)removeObserver:(id)target;
@end
@interface ScrollAndDefaultsProbe : NSObject {
@public unsigned changes,scrolls,ended,dragStarts,dragEnds;
}
- (void)changed:(id)notification;
@end
@implementation ScrollAndDefaultsProbe
- (void)changed:(id)notification {
    (void)notification;
    changes++;
}
- (void)scrollViewDidScroll:(id)scroll { (void)scroll; scrolls++; }
- (void)scrollViewDidEndScrollingAnimation:(id)scroll { (void)scroll; ended++; }
- (void)scrollViewWillBeginDragging:(UIScrollView *)scroll {
    if ([scroll isDragging] && [scroll isTracking]) dragStarts++;
}
- (void)scrollViewDidEndDragging:(UIScrollView *)scroll willDecelerate:(BOOL)decelerate {
    if (![scroll isDragging] && !decelerate) dragEnds++;
}
@end
@interface UIPickerView : UIView
- (void)setDataSource:(id)source;
- (id)dataSource;
- (void)setDelegate:(id)delegate;
- (id)delegate;
- (void)setShowsSelectionIndicator:(BOOL)shows;
- (BOOL)showsSelectionIndicator;
- (int)numberOfComponents;
- (int)numberOfRowsInComponent:(int)component;
- (CGSize)rowSizeForComponent:(int)component;
- (int)selectedRowInComponent:(int)component;
- (void)selectRow:(int)row inComponent:(int)component animated:(BOOL)animated;
- (void)reloadComponent:(int)component;
- (id)viewForRow:(int)row forComponent:(int)component;
- (void)touchesMoved:(id)touches withEvent:(id)event;
- (void)touchesEnded:(id)touches withEvent:(id)event;
- (void)touchesCancelled:(id)touches withEvent:(id)event;
@end
@interface WheelSource : NSObject {
@public int firstRows,calls,lastComponent,lastRow,requests;
}
@end
@implementation WheelSource
- (int)numberOfComponentsInPickerView:(id)picker { (void)picker; return 2; }
- (int)pickerView:(id)picker numberOfRowsInComponent:(int)c { (void)picker; return c?100000:firstRows; }
- (float)pickerView:(id)picker widthForComponent:(int)c { (void)picker; return c?180:100; }
- (float)pickerView:(id)picker rowHeightForComponent:(int)c { (void)picker; return c?30:40; }
- (id)pickerView:(id)picker titleForRow:(int)row forComponent:(int)c {
    (void)picker; (void)c; return row?@"Next":@"First";
}
- (id)pickerView:(id)picker viewForRow:(int)row forComponent:(int)c reusingView:(id)old {
    (void)picker; (void)row; requests++;
    if (!c) return 0;
    return old?old:[[[UIView alloc] initWithFrame:(CGRect){{0,0},{20,20}}] autorelease];
}
- (void)pickerView:(id)picker didSelectRow:(int)row inComponent:(int)c {
    (void)picker; calls++; lastRow=row; lastComponent=c;
}
@end
static unsigned picker_smoke(void) {
    unsigned failures=0;
    WheelSource *source=[[WheelSource alloc] init]; source->firstRows=8;
    UIPickerView *picker=[[UIPickerView alloc] initWithFrame:(CGRect){{0,0},{320,216}}];
    [picker setDelegate:source]; [picker setDataSource:source]; [picker setShowsSelectionIndicator:1];
    failures += [picker dataSource]!=source || [picker delegate]!=source || ![picker showsSelectionIndicator];
    failures += [picker numberOfComponents]!=2 || [picker numberOfRowsInComponent:1]!=100000;
    CGSize size=[picker rowSizeForComponent:1];
    failures += size.height!=30 || size.width!=180;
    [picker selectRow:49999 inComponent:1 animated:1];
    [picker selectRow:4 inComponent:0 animated:0];
    failures += [picker selectedRowInComponent:0]!=4 || [picker selectedRowInComponent:1]!=49999 || source->calls;
    failures += ![picker viewForRow:49999 forComponent:1] || [picker viewForRow:0 forComponent:1]!=0;
    failures += !source->requests || source->requests>40;
    TableTouch *touch=[[TableTouch alloc] init]; id touches=[NSSet setWithObject:touch];
    touch->point=(CGPoint){70,108};
    [picker touchesBegan:touches withEvent:0];
    touch->point.y=28; [picker touchesMoved:touches withEvent:0];
    failures += [picker selectedRowInComponent:0]!=6 || source->calls;
    [picker touchesCancelled:touches withEvent:0];
    failures += [picker selectedRowInComponent:0]!=4 || source->calls;
    touch->point=(CGPoint){200,138};
    [picker touchesBegan:touches withEvent:0]; [picker touchesEnded:touches withEvent:0];
    failures += source->calls!=1 || source->lastRow!=50000 || source->lastComponent!=1;
    touch->point=(CGPoint){70,108}; [picker touchesBegan:touches withEvent:0];
    touch->point.y=188; [picker touchesMoved:touches withEvent:0]; [picker touchesEnded:touches withEvent:0];
    failures += source->calls!=2 || source->lastRow!=2 || source->lastComponent!=0;
    source->firstRows=1; [picker reloadComponent:0];
    failures += [picker selectedRowInComponent:0]!=0 || [picker selectedRowInComponent:1]!=50000;
    [picker setDataSource:0]; [picker setDelegate:0];
    failures += [picker numberOfComponents]!=0;
    [touch release]; [picker release]; [source release];
    return failures;
}
@interface NSNetServiceBrowser : NSObject
- (void)setDelegate:(id)delegate;
- (void)searchForServicesOfType:(id)type inDomain:(id)domain;
- (void)stop;
@end
@interface NSNetService : NSObject
- (id)initWithDomain:(id)domain type:(id)type name:(id)name port:(int)port;
- (void)setDelegate:(id)delegate;
- (id)name;
- (id)addresses;
- (int)port;
- (void)publish;
- (void)resolveWithTimeout:(double)timeout;
@end
@interface OfflineServices : NSObject {
@public int started,stopped,failed,published,resolved,invalid;
}
@end
@implementation OfflineServices
- (void)netServiceBrowserWillSearch:(id)sender { (void)sender; started++; }
- (void)netServiceBrowserDidStopSearch:(id)sender { (void)sender; stopped++; }
- (void)checkFailure:(id)error {
    invalid += [[error objectForKey:@"NSNetServicesErrorCode"] intValue]>=0 ||
        [[error objectForKey:@"NSNetServicesErrorDomain"] intValue]!=10;
}
- (void)netServiceBrowser:(id)sender didNotSearch:(id)error {
    (void)sender; [self checkFailure:error]; failed++;
}
- (void)netService:(id)sender didNotPublish:(id)error {
    (void)sender; [self checkFailure:error]; published++;
}
- (void)netService:(id)sender didNotResolve:(id)error {
    (void)sender; [self checkFailure:error]; resolved++;
}
@end
static unsigned offline_service_smoke(void) {
    unsigned failures=0;
    OfflineServices *delegate=[[OfflineServices alloc] init];
    NSNetServiceBrowser *browser=[[NSNetServiceBrowser alloc] init];
    [browser setDelegate:delegate];
    [browser searchForServicesOfType:@"_fixture._tcp." inDomain:@""];
    [browser stop];
    [browser searchForServicesOfType:@"_fixture._tcp." inDomain:@""];
    NSNetService *service=[[NSNetService alloc] initWithDomain:@"local." type:@"_fixture._tcp." name:@"Test" port:1234];
    failures += [service port]!=1234 || ![[service name] isEqualToString:@"Test"];
    [service setDelegate:delegate]; [service publish];
    failures += delegate->failed!=0 || delegate->published!=0;
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    failures += delegate->started!=2 || delegate->stopped!=1 || delegate->failed!=1 || delegate->published!=1;
    [service resolveWithTimeout:1];
    [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    failures += delegate->resolved!=1 || delegate->invalid || [service addresses]!=0;
    [service setDelegate:0]; [browser setDelegate:0];
    [service release]; [browser release]; [delegate release];
    return failures;
}
static unsigned offset_smoke(void) {
    unsigned failures=0;
    ScrollAndDefaultsProbe *probe=[[ScrollAndDefaultsProbe alloc] init];
    NSUserDefaults *defaults=[NSUserDefaults standardUserDefaults];
    NSNotificationCenter *center=[NSNotificationCenter defaultCenter];
    [defaults removeObjectForKey:@"OffsetTest"];
    [center addObserver:probe selector:@selector(changed:) name:NSUserDefaultsDidChangeNotification object:defaults];
    NSMutableArray *pending=[NSMutableArray arrayWithObject:@"pending"];
    [center addObserver:pending selector:@selector(removeAllObjects) name:NSUserDefaultsDidChangeNotification object:defaults];
    [defaults setInteger:7 forKey:@"OffsetTest"];
    [defaults removeObjectForKey:@"OffsetTest"];
    [center removeObserver:probe];
    [center removeObserver:pending];
    failures += probe->changes!=2 || [pending count]!=0;
    NSMutableString *value=[@"one" mutableCopy];
    [defaults setObject:value forKey:@"SyncTest"];
    failures += ![defaults synchronize] || ![defaults synchronize];
    NSUserDefaults *reader=[[NSUserDefaults alloc] init];
    failures += ![[reader objectForKey:@"SyncTest"] isEqualToString:@"one"];
    [reader release];
    [value appendString:@" more"];
    [value release];
    failures += ![defaults synchronize];
    reader=[[NSUserDefaults alloc] init];
    failures += ![[reader objectForKey:@"SyncTest"] isEqualToString:@"one more"];
    [reader release];
    [defaults removeObjectForKey:@"SyncTest"];
    failures += ![defaults synchronize];
    reader=[[NSUserDefaults alloc] init];
    failures += [reader objectForKey:@"SyncTest"]!=0;
    [reader release];
    UIScrollView *scroll=[[UIScrollView alloc] initWithFrame:(CGRect){{0,0},{120,80}}];
    [scroll setDelegate:probe];
    [scroll setContentSize:(CGSize){200,300}];
    UIEdgeInsets initial=UIEdgeInsetsZero;
    initial.top=3; initial.bottom=7;
    [scroll setContentInset:initial];
    [scroll setScrollIndicatorInsets:initial];
    CGPoint point=[scroll contentOffset];
    failures += point.y!=-3 || [scroll contentInset].top!=3 || [scroll scrollIndicatorInsets].bottom!=7;
    [scroll setContentOffset:(CGPoint){10,20} animated:0];
    [scroll scrollRectToVisible:(CGRect){{180,250},{20,10}} animated:0];
    failures += [scroll contentOffset].x!=80 || [scroll contentOffset].y!=187;
    failures += probe->scrolls!=3;
    failures += ![UIView areAnimationsEnabled];
    [UIView setAnimationsEnabled:0];
    failures += [UIView areAnimationsEnabled];
    [scroll setContentOffset:(CGPoint){12,25} animated:1];
    failures += [scroll contentOffset].y!=25 || probe->scrolls!=4 || probe->ended!=1;
    [UIView setAnimationsEnabled:1];
    failures += ![UIView areAnimationsEnabled] || ![scroll isScrollEnabled];
    TableTouch *touch=[[TableTouch alloc] init];
    NSSet *touches=[NSSet setWithObject:touch];
    touch->point=(CGPoint){20,10}; touch->previous=(CGPoint){20,15};
    [scroll touchesBegan:touches withEvent:0];
    failures += ![scroll isTracking] || [scroll isDragging];
    [scroll touchesMoved:touches withEvent:0];
    [scroll touchesMoved:touches withEvent:0];
    failures += ![scroll isDragging] || probe->dragStarts!=1 || [scroll contentOffset].y!=35;
    [scroll touchesEnded:touches withEvent:0];
    failures += [scroll isDragging] || [scroll isTracking] || [scroll isDecelerating] || probe->dragEnds!=1;
    [scroll touchesBegan:touches withEvent:0];
    [scroll touchesMoved:touches withEvent:0];
    [scroll setScrollEnabled:0];
    [scroll touchesCancelled:touches withEvent:0];
    failures += [scroll isDragging] || [scroll isTracking] || probe->dragEnds!=2;
    [scroll setScrollEnabled:1];
    [scroll setContentSize:(CGSize){20,20}];
    [scroll setContentInset:UIEdgeInsetsZero];
    [scroll setContentOffset:(CGPoint){0,0}];
    [scroll setAlwaysBounceVertical:1];
    failures += ![scroll bounces] || ![scroll alwaysBounceVertical] || [scroll alwaysBounceHorizontal];
    [UIView setAnimationsEnabled:0];
    [scroll touchesBegan:touches withEvent:0];
    [scroll touchesMoved:touches withEvent:0];
    failures += [scroll contentOffset].y<=0 || [scroll contentOffset].y>=5;
    [scroll touchesEnded:touches withEvent:0];
    failures += [scroll contentOffset].y!=0;
    [scroll setBounces:0];
    [scroll touchesBegan:touches withEvent:0];
    [scroll touchesMoved:touches withEvent:0];
    failures += [scroll contentOffset].y!=0 || [scroll isDragging];
    [scroll touchesEnded:touches withEvent:0];
    [UIView setAnimationsEnabled:1];
    [touch release];
    [scroll setDelegate:0]; [scroll release]; [probe release];
    UIButton *b=[UIButton buttonWithType:0];
    [b setFrame:(CGRect){{0,0},{120,50}}];
    [b setContentEdgeInsets:initial];
    UIEdgeInsets title={0,8,0,2};
    [b setTitleEdgeInsets:title];
    [b setImageEdgeInsets:title];
    CGRect frame=[[b titleLabel] frame];
    failures += frame.origin.x!=8 || frame.origin.y!=3 || frame.size.width!=110 || frame.size.height!=40;
    failures += [b imageEdgeInsets].right!=2;
    [b setTitle:@"Test" forState:0];
    [b setContentHorizontalAlignment:1];
    [b setContentVerticalAlignment:1];
    CGRect left=[[b titleLabel] frame];
    [b setContentHorizontalAlignment:2];
    [b setContentVerticalAlignment:2];
    CGRect right=[[b titleLabel] frame];
    failures += [b contentHorizontalAlignment]!=2 || left.origin.x>=right.origin.x || left.origin.y>=right.origin.y;
    ToolbarTarget *target=[[ToolbarTarget alloc] initWithFrame:(CGRect){{0,0},{10,10}}];
    [b addTarget:target action:@selector(pressed:) forControlEvents:1];
    [b addTarget:target action:@selector(pressed:) forControlEvents:3];
    [b sendActionsForControlEvents:3];
    failures += [b allControlEvents]!=3 || target->sender!=b || target->calls!=1;
    [b removeTarget:target action:@selector(pressed:) forControlEvents:1];
    [b sendActionsForControlEvents:1]; [b sendActionsForControlEvents:2];
    failures += [b allControlEvents]!=2 || target->calls!=2;
    [b removeTarget:0 action:0 forControlEvents:~0u];
    failures += [b allControlEvents]!=0;
    [target release];
    printf("S5LBOX-HLE-OFFSETS %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
extern const unsigned char in6addr_any[16],in6addr_loopback[16];
extern const void *CFAllocatorGetDefault(void);
extern id kSecClass,kSecClassGenericPassword,kSecAttrService;
extern int SecItemCopyMatching(id query,id *result);
extern int SecItemAdd(id attributes,id *result);
extern int SecItemUpdate(id query,id attributes);
extern int SecItemDelete(id query);
extern int inet_pton(int,const char *,void *);
extern const char *inet_ntop(int,const void *,char *,unsigned);
extern unsigned inet_addr(const char *);
static unsigned system_symbol_smoke(void) {
    unsigned failures=0;
    unsigned char address[16]={42};
    char text[46]="unchanged";
    failures += inet_pton(2,"offline.invalid",address)!=0 || address[0]!=42;
    failures += inet_addr("offline.invalid")!=~0u;
    failures += inet_pton(2,"192.0.2.33",address)!=1 || address[0]!=192 || address[3]!=33;
    failures += inet_ntop(2,address,text,4)!=0 || strcmp(text,"unchanged");
    failures += inet_ntop(2,address,text,sizeof text)!=text || strcmp(text,"192.0.2.33");
    failures += inet_pton(30,"2001:db8::1",address)!=1;
    failures += inet_ntop(30,address,text,sizeof text)!=text || strcmp(text,"2001:db8::1");
    failures += inet_pton(-1,"",address)!=-1;
    const void *allocator=CFAllocatorGetDefault();
    failures += !allocator || CFAllocatorGetDefault()!=allocator;
    for (unsigned i=0;i<16;i++) {
        failures += in6addr_any[i]!=0 || in6addr_loopback[i]!=(i==15);
    }
    failures += UIWindowLevelNormal!=0 || UIWindowLevelStatusBar!=1000 || UIWindowLevelAlert!=2000;
    UIWindow *window=[[UIWindow alloc] initWithFrame:(CGRect){{0,0},{32,32}}];
    failures += [window windowLevel]!=UIWindowLevelNormal;
    [window setWindowLevel:UIWindowLevelAlert+1];
    failures += [window windowLevel]!=2001;
    [window release];
    failures += !kSecClass || !kSecClassGenericPassword || !kSecAttrService;
    id query=[NSDictionary dictionaryWithObject:kSecClassGenericPassword forKey:kSecClass];
    id result=query;
    failures += SecItemCopyMatching(query,&result)!=-25291 || result!=0;
    result=query;
    failures += SecItemAdd(query,&result)!=-25291 || result!=0;
    failures += SecItemUpdate(0,0)!=-25291 || SecItemDelete(0)!=-25291;
    printf("S5LBOX-HLE-SYSTEM-SYMBOLS %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface NSObject (Observation)
- (void)addObserver:(id)observer forKeyPath:(id)key options:(unsigned)options context:(void *)context;
- (void)removeObserver:(id)observer forKeyPath:(id)key;
- (void)removeObserver:(id)observer forKeyPath:(id)key context:(void *)context;
- (void)willChangeValueForKey:(id)key;
- (void)didChangeValueForKey:(id)key;
@end
extern id NSKeyValueChangeKindKey,NSKeyValueChangeOldKey,NSKeyValueChangeNewKey;
extern id NSKeyValueChangeNotificationIsPriorKey;
@interface ObservedModel : NSObject {
    long long _distance;
    int _loose, _manual;
    ObservedModel *_child;
}
- (long long)distance;
- (void)setDistance:(long long)n;
- (void)setChild:(ObservedModel *)child;
- (void)setManual:(int)value;
@end
@implementation ObservedModel
+ (BOOL)automaticallyNotifiesObserversForKey:(id)key {
    return ![key isEqualToString:@"manual"];
}
- (long long)distance { return _distance; }
- (void)setDistance:(long long)n { _distance=n; }
- (void)setChild:(ObservedModel *)child { _child=child; }
- (ObservedModel *)child { return _child; }
- (int)manual { return _manual; }
- (void)setManual:(int)value { _manual=value; }
@end
@interface ObservationProbe : NSObject {
@public
    unsigned notifications,prior,errors;
    id root,expected;
    long long lastOld,lastNew;
    BOOL detach;
}
@end
@implementation ObservationProbe
- (void)observeValueForKeyPath:(id)path ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    errors += context!=self || object!=root || ![path isEqualToString:expected];
    errors += [[change objectForKey:NSKeyValueChangeKindKey] longValue]!=1;
    id old=[change objectForKey:NSKeyValueChangeOldKey],value=[change objectForKey:NSKeyValueChangeNewKey];
    if ([change objectForKey:NSKeyValueChangeNotificationIsPriorKey]) {
        prior++;
        errors += value!=0 || !old || [old longLongValue]!=[object distance];
    } else {
        notifications++;
        lastOld=old?[old longLongValue]:-1;
        lastNew=value?[value longLongValue]:-1;
    }
    if (detach) [object removeObserver:self forKeyPath:path context:self];
}
@end
static unsigned observation_smoke(void) {
    unsigned failures=0;
    id pool=[[NSAutoreleasePool alloc] init];
    ObservedModel *model=[[ObservedModel alloc] init];
    ObservedModel *a=[[ObservedModel alloc] init],*b=[[ObservedModel alloc] init];
    ObservationProbe *observer=[[ObservationProbe alloc] init];
    observer->root=model; observer->expected=@"distance";
    [model addObserver:observer forKeyPath:@"distance" options:15 context:observer];
    failures += observer->notifications!=1 || observer->lastOld!=-1 || observer->lastNew!=0;
    [model setDistance:0x100000007LL];
    failures += observer->prior!=1 || observer->notifications!=2 || observer->lastOld!=0 || observer->lastNew!=0x100000007LL;
    [model removeObserver:observer forKeyPath:@"distance"];
    [model setDistance:12];
    failures += observer->notifications!=2 || [model distance]!=12;
    observer->expected=@"manual";
    [model addObserver:observer forKeyPath:@"manual" options:3 context:observer];
    [model setManual:14];
    failures += observer->notifications!=2;
    [model willChangeValueForKey:@"manual"];
    [model setManual:18];
    [model didChangeValueForKey:@"manual"];
    failures += observer->notifications!=3 || observer->lastOld!=14 || observer->lastNew!=18;
    [model removeObserver:observer forKeyPath:@"manual"];
    observer->expected=@"loose";
    [model addObserver:observer forKeyPath:@"loose" options:3 context:observer];
    [model setValue:[NSNumber numberWithInt:45] forKey:@"loose"];
    failures += observer->notifications!=4 || observer->lastOld!=0 || observer->lastNew!=45;
    [model removeObserver:observer forKeyPath:@"loose"];
    [a setDistance:3]; [b setDistance:4];
    [model setChild:a];
    observer->expected=@"child.distance";
    [model addObserver:observer forKeyPath:observer->expected options:3 context:observer];
    [model setChild:b];
    failures += observer->notifications!=5 || observer->lastOld!=3 || observer->lastNew!=4;
    [a setDistance:99];
    failures += observer->notifications!=5;
    observer->detach=1;
    [b setDistance:26]; [b setDistance:33];
    failures += observer->notifications!=6 || observer->lastOld!=4 || observer->lastNew!=26;
    failures += observer->errors;
    [b addObserver:observer forKeyPath:@"distance" options:3 context:observer];
    failures += [observer retainCount]!=1;
    [observer release]; [b setDistance:90];
    [model release]; [a release]; [b release];
    [pool release];
    printf("S5LBOX-HLE-OBSERVATION %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
@interface NSPropertyListSerialization : NSObject
+ (id)dataFromPropertyList:(id)value format:(unsigned)format errorDescription:(id *)error;
+ (id)propertyListFromData:(id)data mutabilityOption:(unsigned)options format:(unsigned *)format errorDescription:(id *)error;
@end
@interface NSInputStream : NSObject
+ (id)inputStreamWithData:(id)data;
- (void)open;
- (void)close;
- (int)read:(unsigned char *)buffer maxLength:(unsigned)length;
- (unsigned)streamStatus;
- (id)streamError;
@end
extern CFTypeID CFReadStreamGetTypeID(void);
extern CFTypeID CFWriteStreamGetTypeID(void);
extern CFTypeID CFHostGetTypeID(void);
extern id CFHostCreateWithName(void *,id);
extern id CFHostGetNames(id,unsigned char *);
extern id CFHostGetAddressing(id,unsigned char *);
extern unsigned char CFHostStartInfoResolution(id,int,int *);
extern unsigned char CFHostSetClient(id,void *,void *);
extern void CFHostCancelInfoResolution(id,int);
extern void CFStreamCreatePairWithSocketToCFHost(void *,id,int,id *,id *);
extern _Bool CFWriteStreamOpen(id);
extern _Bool CFWriteStreamCanAcceptBytes(id);
extern unsigned CFWriteStreamGetStatus(id);
extern int CFWriteStreamWrite(id,const unsigned char *,int);
extern void CFWriteStreamClose(id);
extern id CFReadStreamCreateWithFile(void *,id url);
extern _Bool CFReadStreamOpen(id stream);
extern void CFReadStreamClose(id stream);
extern _Bool CFReadStreamHasBytesAvailable(id stream);
extern unsigned CFReadStreamGetStatus(id stream);
extern int CFReadStreamRead(id stream,unsigned char *,int);
extern id CFPropertyListCreateFromStream(void *,id,int,unsigned,unsigned *,id *);
static unsigned stream_smoke(NSData *data,unsigned format) {
    unsigned failures=0;
    id host=CFHostCreateWithName(0,@"offline.invalid");
    failures += !host || CFGetTypeID(host)!=CFHostGetTypeID();
    unsigned char ready=0;
    id names=CFHostGetNames(host,&ready);
    failures += !ready || [names count]!=1 || ![[names objectAtIndex:0] isEqualToString:@"offline.invalid"];
    failures += CFHostGetAddressing(host,&ready)!=0 || ready;
    int why[2]={0,0};
    failures += !CFHostSetClient(host,0,0);
    failures += CFHostStartInfoResolution(host,0,why) || why[0]!=1 || why[1]!=50;
    failures += !CFHostStartInfoResolution(host,1,why) || why[0] || why[1];
    CFHostCancelInfoResolution(host,0);
    id incoming=0,outgoing=0;
    CFStreamCreatePairWithSocketToCFHost(0,host,80,&incoming,&outgoing);
    failures += !incoming || !outgoing || incoming==outgoing;
    failures += CFGetTypeID(incoming)!=CFReadStreamGetTypeID() || CFGetTypeID(outgoing)!=CFWriteStreamGetTypeID();
    failures += CFReadStreamGetStatus(incoming)!=0 || CFWriteStreamGetStatus(outgoing)!=0;
    failures += CFReadStreamOpen(incoming) || CFWriteStreamOpen(outgoing);
    failures += CFReadStreamGetStatus(incoming)!=7 || CFWriteStreamGetStatus(outgoing)!=7;
    failures += CFWriteStreamCanAcceptBytes(outgoing) || CFWriteStreamWrite(outgoing,(const unsigned char *)"X",1)!=-1;
    failures += [(NSError *)[incoming streamError] code]!=-1009 || [(NSError *)[outgoing streamError] code]!=-1009;
    CFReadStreamClose(incoming); CFWriteStreamClose(outgoing);
    failures += CFReadStreamGetStatus(incoming)!=6 || CFWriteStreamGetStatus(outgoing)!=6;
    CFRelease(incoming); CFRelease(outgoing);
    CFStreamCreatePairWithSocketToCFHost(0,host,443,0,&outgoing);
    CFRelease(host);
    failures += !outgoing || CFWriteStreamOpen(outgoing);
    CFRelease(outgoing);
    CFStreamCreatePairWithSocketToCFHost(0,0,80,&incoming,&outgoing);
    failures += incoming!=0 || outgoing!=0;
    id path=[NSTemporaryDirectory() stringByAppendingPathComponent:@"hle-guest-stream.plist"];
    NSFileManager *fm=[NSFileManager defaultManager];
    id url=[NSURL fileURLWithPath:path];
    id stream=CFReadStreamCreateWithFile(0,url);
    failures += !stream || CFGetTypeID(stream)!=CFReadStreamGetTypeID();
    failures += ![fm createFileAtPath:path contents:data attributes:0];
    failures += CFReadStreamGetStatus(stream)!=0 || !CFReadStreamOpen(stream);
    failures += !CFReadStreamHasBytesAvailable(stream) || CFReadStreamGetStatus(stream)!=2;
    id error=@"old";
    unsigned actual=0;
    id plist=CFPropertyListCreateFromStream(0,stream,0,1,&actual,&error);
    failures += !plist || actual!=format || error!=0;
    failures += ![[plist objectForKey:@"value"] isEqualToString:@"test"];
    if (plist) CFRelease(plist);
    unsigned char buf[16];
    failures += CFReadStreamRead(stream,buf,sizeof buf)!=0 || CFReadStreamGetStatus(stream)!=5;
    CFReadStreamClose(stream);
    failures += CFReadStreamGetStatus(stream)!=6 || CFReadStreamOpen(stream);
    CFRelease(stream);
    failures += ![fm removeItemAtPath:path error:0];
    stream=CFReadStreamCreateWithFile(0,url);
    failures += CFReadStreamOpen(stream) || CFReadStreamGetStatus(stream)!=7 || ![stream streamError];
    CFRelease(stream);
    NSObject *plain=[[NSObject alloc] init];
    id desc=[plain description];
    failures += [plain isProxy] || !desc || strncmp([desc UTF8String],"<NSObject: 0x",13)!=0;
    failures += ![[plain debugDescription] isEqualToString:desc];
    [plain release];

    NSData *empty=[NSData dataWithBytes:"" length:0];
    error=0;
    failures += ![empty writeToFile:path options:2 error:&error];
    failures += ![data writeToURL:url atomically:1];
    failures += [empty writeToURL:url options:2 error:&error] || [error code]!=516;
    NSData *readback=[NSData dataWithContentsOfURL:url options:0 error:0];
    failures += [readback length]!=[data length] || memcmp([readback bytes],[data bytes],[data length])!=0;
    error=0;
    failures += [data writeToURL:[NSURL URLWithString:@"fixture:unsupported"] options:0 error:&error] || [error code]!=518;
    failures += ![empty writeToURL:url atomically:1];
    readback=[NSData dataWithContentsOfURL:url options:0 error:0];
    failures += !readback || [readback length]!=0;
    failures += ![fm removeItemAtPath:path error:0];

    NSInputStream *bytes=[NSInputStream inputStreamWithData:data];
    [bytes open];
    plist=CFPropertyListCreateFromStream(0,bytes,(int)[data length],0,0,0);
    failures += !plist || ![[plist objectForKey:@"value"] isEqualToString:@"test"];
    if (plist) CFRelease(plist);
    [bytes close];
    bytes=[NSInputStream inputStreamWithData:[NSData dataWithBytes:"abc" length:3]];
    [bytes open];
    failures += CFReadStreamRead(bytes,buf,1)!=1 || buf[0]!='a';
    failures += [bytes read:buf maxLength:1]!=1 || buf[0]!='b';
    failures += CFPropertyListCreateFromStream(0,bytes,5,0,0,&error)!=0 || !error;
    [error release]; [bytes close];
    printf("S5LBOX-HLE-STREAM %s format=%u failures=%u\n",failures?"FAIL":"PASS",format,failures);
    return failures;
}

static unsigned serialization_smoke(void) {
    unsigned failures=0;
    id pool=[[NSAutoreleasePool alloc] init];
    NSDate *date=[NSDate dateWithTimeIntervalSinceReferenceDate:-1234];
    NSDictionary *values=[NSDictionary dictionaryWithObjectsAndKeys:@"test",@"value",date,@"date",0];
    for (unsigned format=100;format<=200;format+=100) {
        id error=@"previous";
        NSData *data=[NSPropertyListSerialization dataFromPropertyList:values format:format errorDescription:&error];
        failures += error!=0 || [data length]==0;
        failures += stream_smoke(data,format);
        unsigned detected=0;
        error=@"previous";
        id copy=[NSPropertyListSerialization propertyListFromData:data mutabilityOption:1 format:&detected errorDescription:&error];
        failures += detected!=format || error!=0 || ![[copy objectForKey:@"value"] isEqualToString:@"test"];
        failures += [(NSDate *)[copy objectForKey:@"date"] timeIntervalSinceReferenceDate]!=-1234;
    }
    id error=0;
    failures += [NSPropertyListSerialization dataFromPropertyList:[NSNull null] format:200 errorDescription:&error]!=0 || !error;
    [error release]; error=0;
    NSData *bad=[NSData dataWithBytes:"oops" length:4];
    failures += [NSPropertyListSerialization propertyListFromData:bad mutabilityOption:0 format:0 errorDescription:&error]!=0 || !error;
    [error release];
    UIViewController *probe=[[UIViewController alloc] initWithNibName:@"Example" bundle:0];
    failures += ![[probe nibName] isEqualToString:@"Example"] || [probe nibBundle]!=[NSBundle mainBundle] || [probe isViewLoaded];
    [probe release];
    [pool release];
    printf("S5LBOX-HLE-SERIALIZATION %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
extern int CFNumberGetType(id);
extern int CFNumberGetByteSize(id);
extern BOOL CFNumberIsFloatType(id);
extern float rintf(float);
static unsigned number_storage_smoke(void) {
    unsigned failures=0;
    id pool=[[NSAutoreleasePool alloc] init];
    id numbers[]={[NSNumber numberWithChar:1],[NSNumber numberWithInt:37],
        [NSNumber numberWithLongLong:123456789012LL],[NSNumber numberWithFloat:1.5f],
        [NSNumber numberWithDouble:-3.75]};
    int types[]={1,3,4,5,6}, sizes[]={1,4,8,4,8};
    for (unsigned i=0;i<5;i++) {
        failures += CFNumberGetType(numbers[i])!=types[i] || CFNumberGetByteSize(numbers[i])!=sizes[i];
        failures += !!CFNumberIsFloatType(numbers[i])!=(i>=3);
    }
    float (*volatile nearest)(float)=rintf;
    failures += nearest(2.5f)!=2 || nearest(3.5f)!=4 || nearest(-1.5f)!=-2;
    [pool release];
    printf("S5LBOX-HLE-NUMBER-STORAGE %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned positional_format_smoke(void) {
    unsigned failures=0;
    id pool=[[NSAutoreleasePool alloc] init];
    NSString *distance=[NSString stringWithFormat:@"You ran %1$dm",245];
    failures += ![distance isEqualToString:@"You ran 245m"];
    NSString *label=[NSString stringWithFormat:@"%2$@ %3$04d %1$lld %2$@ %%",9000000012LL,@"Run",7];
    failures += ![label isEqualToString:@"Run 0007 9000000012 Run %"];
    NSString *amount=[NSString stringWithFormat:@"%3$*2$.*1$f",2,6,1.25];
    failures += ![amount isEqualToString:@"  1.25"];
    char line[128];
    snprintf(line,sizeof(line),"%3$d %1$lld %2$.2f %3$d",-9000000012LL,1.25,11);
    failures += strcmp(line,"11 -9000000012 1.25 11")!=0;
    snprintf(line,sizeof(line),"%04d %.*f %s",7,1,2.25,"ok");
    failures += strcmp(line,"0007 2.2 ok")!=0;
    [pool release];
    printf("S5LBOX-HLE-POSITIONAL-FORMAT %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
typedef struct { const char *file; const void *base; const char *symbol; const void *address; } ImageAddress;
extern int dladdr(const void *,ImageAddress *);
extern unsigned _dyld_image_count(void);
extern const unsigned *_dyld_get_image_header(unsigned);
extern const char *_dyld_get_image_name(unsigned);
extern int _dyld_get_image_vmaddr_slide(unsigned);
typedef void (*ImageObserver)(const unsigned *,int);
extern void _dyld_register_func_for_add_image(ImageObserver);
extern void _dyld_register_func_for_remove_image(ImageObserver);
static unsigned imageIndex,imageErrors;
static void added_image(const unsigned *header,int slide) {
    unsigned index=imageIndex++;
    const char *name=_dyld_get_image_name(index);
    imageErrors += !header || *header!=0xfeedface || header!=_dyld_get_image_header(index);
    imageErrors += !name || name[0]!='/' || name!=_dyld_get_image_name(index);
    ImageAddress address={0};
    imageErrors += !dladdr(header,&address) || address.base!=header || address.file!=name;
    imageErrors += slide!=_dyld_get_image_vmaddr_slide(index) || (index==0 && slide!=0);
}
static void removed_image(const unsigned *header,int slide) {
    (void)header; (void)slide;
    imageErrors++;
}

extern int sigprocmask(int,const unsigned *,unsigned *);
extern int sigsetjmp(int *,int) __attribute__((returns_twice));
extern void siglongjmp(int *,int) __attribute__((noreturn));
static __attribute__((noinline)) unsigned jump_smoke(int save) {
    unsigned block=2, replacement=4, observed=0;
    int context[30]={0};
    context[29]=0x55667788;
    sigprocmask(3,&block,0);
    volatile unsigned calls=0;
    int value=sigsetjmp(context,save);
    if (!value && !calls) {
        calls++;
        sigprocmask(3,&replacement,0);
        siglongjmp(context,save?0:7);
    }
    return calls!=1 || value!=(save?1:7) || context[29]!=0x55667788 ||
        sigprocmask(0,0,&observed)!=0 || observed!=(save?block:replacement);
}

static unsigned loader_and_mask_smoke(void) {
    unsigned failures=0, count=_dyld_image_count();
    ImageAddress info={0};
    failures += dladdr(0,&info)!=0 || dladdr(&info,&info)!=0 || dladdr(added_image,0)!=0;
    failures += !dladdr(added_image,&info) || info.base!=_dyld_get_image_header(0);
    failures += info.file!=_dyld_get_image_name(0) || (!!info.address)!=(!!info.symbol);
    imageIndex=imageErrors=0;
    _dyld_register_func_for_add_image(added_image);
    _dyld_register_func_for_remove_image(removed_image);
    failures += !count || imageIndex!=count || imageErrors;
    failures += _dyld_get_image_header(count)!=0 || _dyld_get_image_name(count)!=0 ||
        _dyld_get_image_vmaddr_slide(count)!=0;
    unsigned old=0,observed=0,change=0x10102;
    failures += sigprocmask(3,&change,&old)!=0;
    failures += sigprocmask(0,0,&observed)!=0 || observed!=2;
    failures += sigprocmask(9,&change,0)!=-1;
    change=4;
    failures += sigprocmask(1,&change,&observed)!=0 || observed!=2;
    failures += sigprocmask(2,&change,&observed)!=0 || observed!=6;
    failures += jump_smoke(1);
    failures += jump_smoke(0);
    failures += sigprocmask(3,&old,0)!=0;
    printf("S5LBOX-HLE-LOADER-AND-MASK %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}

typedef struct { void *base; unsigned size; int flags; } HLESignalStack;
extern int sigaltstack(const HLESignalStack *,HLESignalStack *);
static unsigned runtime_io_smoke(void) {
    unsigned failures=0;
    HLESignalStack stack={malloc(32768),32768,0}, previous={0}, current={0};
    HLESignalStack small={stack.base,127,0}, disabled={0,0,4};
    failures += sigaltstack(&stack,&previous)!=0 || previous.flags!=4;
    failures += sigaltstack(&small,0)!=-1 || sigaltstack(0,&current)!=0;
    failures += current.base!=stack.base || current.size!=stack.size || current.flags!=0;
    failures += sigaltstack(&disabled,&previous)!=0 || previous.base!=stack.base;
    failures += sigaltstack(0,&current)!=0 || current.flags!=4;
    free(stack.base);
    char path[1024];
    snprintf(path,sizeof path,"%s/Documents/stream-test.txt",getenv("HOME"));
    FILE *stream=fopen(path,"w+");
    if (!stream) return failures+1;
    failures += fprintf(stream,"word %d",34)!=7;
    failures += freopen(path,"r",stream)!=stream;
    failures += fgetc(stream)!='w' || ungetc('x',stream)==EOF;
    failures += freopen(path,"a",stream)!=stream;
    failures += fputs("!",stream)==EOF;
    failures += freopen(path,"rb",stream)!=stream;
    char check[9]={0};
    failures += fread(check,1,8,stream)!=8 || memcmp(check,"word 34!",8)!=0;
    failures += freopen(path,"w+b",stream)!=stream;
    // A signed char is promoted to int before it reaches fputc. In
    // particular, writing -1 is a successful 0xff byte, not EOF.
    for (int byte=-128;byte<128;byte++) failures += fputc(byte,stream)!=(unsigned char)byte;
    failures += fputc(0x141,stream)!='A' || ftell(stream)!=257;
    failures += fseek(stream,0,SEEK_SET)!=0;
    unsigned char binary[257]={0};
    failures += fread(binary,1,sizeof binary,stream)!=sizeof binary;
    for (int i=0;i<256;i++) failures += binary[i]!=(unsigned char)(i-128);
    failures += binary[256]!='A' || ungetc(EOF,stream)!=EOF || ungetc(-2,stream)!=254;
    failures += fread(binary,1,2,stream)!=1 || binary[0]!=254 || ftell(stream)!=257;
    failures += freopen(path,"w+",stream)!=stream;
    failures += fputs("abc\ntail",stream)==EOF || fseek(stream,0,SEEK_SET)!=0;
    memset(check,'?',sizeof check);
    failures += fgets(check,1,stream)!=check || check[0]!=0 || ftell(stream)!=0;
    failures += fgets(check,4,stream)!=check || strcmp(check,"abc")!=0 || check[4]!='?';
    failures += fgets(check,4,stream)!=check || strcmp(check,"\n")!=0;
    failures += fgets(check,sizeof check,stream)!=check || strcmp(check,"tail")!=0;
    failures += fgets(check,sizeof check,stream)!=NULL;
    failures += fclose(stream)!=0 || remove(path)!=0;
    printf("S5LBOX-HLE-RUNTIME-IO %s failures=%u\n",failures?"FAIL":"PASS",failures);
    return failures;
}
static unsigned foundation_compat_smoke(void) {
    UIScreen *screen=[UIScreen mainScreen];
    UIScreenMode *mode=[screen currentMode];
    CGSize size=[mode size]; CGRect bounds=[screen bounds];
    unsigned screenFailures=!mode || mode!=[screen preferredMode] || size.width!=320 || size.height!=480 ||
        bounds.size.width!=size.width || bounds.size.height!=size.height || [mode pixelAspectRatio]!=1;
    [screen setCurrentMode:mode];
    screenFailures += [screen currentMode]!=mode || [[screen availableModes] count]!=1;
    unsigned failures=loader_and_mask_smoke()+hmac_smoke()+invocation_smoke()+system_symbol_smoke()+image_context_smoke()+bitmap_format_smoke()+offset_smoke()+offline_request_smoke()+offline_service_smoke()+picker_smoke()+number_formatter_smoke()+object_copy_smoke()+byte_conversion_smoke()+navigation_smoke()+gradient_smoke()+document_smoke()+slider_smoke()+segment_smoke()+tab_smoke()+path_smoke()+pattern_smoke()+sized_text_smoke()+text_input_smoke()+calendar_smoke()+glyph_smoke();
    failures += serialization_smoke()+quartz_paint_smoke();
    failures += observation_smoke();
    failures += number_storage_smoke()+positional_format_smoke()+rounding_smoke()+decimal_smoke()+keyframe_smoke();
    failures += runtime_io_smoke();
    id domain=kCFPreferencesCurrentApplication,key=@"CompatibilityValue";
    unsigned char valid=9;
    CFPreferencesSetAppValue(key,0,domain);
    failures += CFPreferencesGetAppBooleanValue(key,domain,&valid) || valid;
    CFPreferencesSetAppValue(key,@"yEs",domain);
    failures += !CFPreferencesGetAppBooleanValue(key,domain,&valid) || !valid;
    CFPreferencesSetAppValue(key,@"false",domain);
    failures += CFPreferencesGetAppBooleanValue(key,domain,&valid) || !valid;
    CFPreferencesSetAppValue(key,@"1",domain);
    failures += CFPreferencesGetAppBooleanValue(key,domain,&valid) || valid;
    failures += CFPreferencesGetAppIntegerValue(key,domain,&valid)!=1 || !valid;
    CFPreferencesSetAppValue(key,[NSNumber numberWithDouble:1.0],domain);
    failures += CFPreferencesGetAppBooleanValue(key,domain,&valid) || valid;
    failures += CFPreferencesGetAppIntegerValue(key,domain,&valid)!=0 || valid;
    CFPreferencesSetAppValue(key,[NSNumber numberWithBool:1],domain);
    failures += !CFPreferencesGetAppBooleanValue(key,domain,NULL);
    failures += CFPreferencesGetAppIntegerValue(key,domain,&valid)!=0 || valid;
    CFPreferencesSetAppValue(key,@" -42",domain);
    failures += CFPreferencesGetAppIntegerValue(key,domain,&valid)!=-42 || !valid;
    CFPreferencesSetAppValue(key,@"42oops",domain);
    failures += CFPreferencesGetAppIntegerValue(key,domain,&valid)!=0 || valid;
    CFPreferencesSetAppValue(key,0,domain);
    failures += CFPreferencesCopyAppValue(key,domain)!=0;
    failures += !CFPreferencesAppSynchronize(domain);

    unsigned value=0;
    NSScanner *scanner=[NSScanner scannerWithString:@" 0x12Ab! FFFFFFFFFFF."];
    failures += ![scanner scanHexInt:&value] || value!=0x12ab || [scanner scanLocation]!=7;
    [scanner setScanLocation:8];
    failures += ![scanner scanHexInt:&value] || value!=0xffffffffu || [scanner scanLocation]!=20;
    scanner=[NSScanner scannerWithString:@"0Xff!"];
    failures += ![scanner scanHexInt:NULL] || [scanner scanLocation]!=4;
    scanner=[NSScanner scannerWithString:@"0x"];
    failures += ![scanner scanHexInt:&value] || value || [scanner scanLocation]!=1;
    scanner=[NSScanner scannerWithString:@""];
    failures += [scanner scanHexInt:&value];
    scanner=[NSScanner scannerWithString:@"  xyz"];
    failures += [scanner scanHexInt:&value];
    unsigned long long wide=0;
    scanner=[NSScanner scannerWithString:@"10000000000000000!"];
    failures += ![scanner scanHexLongLong:&wide] || wide!=~0ULL || [scanner scanLocation]!=17;

    CancelTarget *target=[[CancelTarget alloc] init],*other=[[CancelTarget alloc] init];
    NSRunLoop *loop=[NSRunLoop currentRunLoop];
    [target performSelector:@selector(ended:) withObject:0 afterDelay:1000];
    [target performSelector:@selector(cancelled:) withObject:0 afterDelay:1000];
    [other performSelector:@selector(ended:) withObject:0 afterDelay:1000];
    failures += [target retainCount]!=3 || [other retainCount]!=2;
    [loop cancelPerformSelector:@selector(ended:) target:target argument:0];
    failures += [target retainCount]!=2 || [other retainCount]!=2;
    [loop cancelPerformSelectorsWithTarget:target];
    failures += [target retainCount]!=1 || [other retainCount]!=2;
    [NSObject cancelPreviousPerformRequestsWithTarget:other];
    failures += [other retainCount]!=1;
    [target release]; [other release];
    CATransition *transition=[CATransition animation];
    failures += ![[transition type] isEqualToString:@"fade"] || [transition subtype]!=0;
    failures += [transition startProgress]!=0 || [transition endProgress]!=1;
    NSMutableString *direction=[NSMutableString stringWithString:kCATransitionFromLeft];
    [transition setType:@"push"]; [transition setSubtype:direction];
    [direction setString:@"fromRight"];
    [transition setStartProgress:0.25f]; [transition setEndProgress:0.75f];
    CATransition *copy=[transition copy];
    [transition setSubtype:0]; [transition setType:@"reveal"];
    failures += ![[copy type] isEqualToString:@"push"] || ![[copy subtype] isEqualToString:kCATransitionFromLeft];
    failures += [copy startProgress]!=0.25f || [copy endProgress]!=0.75f;
    NSObject *owner=[[NSObject alloc] init];
    [copy setDelegate:owner]; [copy setDelegate:owner];
    failures += [owner retainCount]!=2;
    [copy setDelegate:0]; failures += [owner retainCount]!=1;
    [copy release]; [owner release];
    CABasicAnimation *basic=[CABasicAnimation animationWithKeyPath:@"opacity"];
    NSNumber *from=[[NSNumber alloc] initWithUnsignedLong:1];
    [basic setFromValue:from]; [basic setFromValue:from];
    [basic setToValue:[NSNumber numberWithInt:2]];
    [basic setByValue:[NSNumber numberWithInt:3]];
    failures += [from retainCount]!=2;
    CABasicAnimation *basicCopy=[basic copy];
    [basic setFromValue:0];
    failures += [basicCopy fromValue]!=from || [from retainCount]!=2;
    failures += [[basicCopy toValue] longValue]!=2 || [[basicCopy byValue] longValue]!=3;
    failures += ![[basicCopy keyPath] isEqualToString:@"opacity"];
    [basicCopy release]; failures += [from retainCount]!=1; [from release];
    return failures+screenFailures+kvc_smoke()+sort_smoke()+toolbar_smoke()+redraw_smoke()+transaction_smoke()+archive_smoke()+passive_view_smoke()+toolbar_archive_smoke()+geometry_dictionary_smoke()+progress_view_smoke()+cell_background_smoke()+scanner_string_smoke()+binary_heap_smoke()+thread_identity_smoke()+condition_smoke()+spinlock_smoke()+thread_dispatch_smoke()+png_export_smoke()+file_manager_lifetime_smoke()+text_shadow_smoke()+control_lifetime_smoke()+view_order_smoke();
}

int main(int argc,char **argv) {
    (void)[[NSAutoreleasePool alloc] init];
    if (argc>1 && !strcmp(argv[1],"--transition-smoke")) {
        return UIApplicationMain(argc,argv,0,@"TransitionProbeDelegate");
    }
    if (argc>1 && !strcmp(argv[1],"--foundation-compat-smoke")) {
        unsigned failures=foundation_compat_smoke();
        UIApplication *application=[[UIApplication alloc] init];
        failures+=[application isNetworkActivityIndicatorVisible];
        failures+=[application statusBarOrientationAnimationDuration]<=0;
        [application setNetworkActivityIndicatorVisible:1];
        failures+=![[UIApplication sharedApplication] isNetworkActivityIndicatorVisible];
        [application setNetworkActivityIndicatorVisible:0];
        failures+=[application isNetworkActivityIndicatorVisible];
        printf("S5LBOX-HLE-FOUNDATION-COMPAT %s failures=%u\n",failures?"FAIL":"PASS",failures);
        return failures?1:0;
    }
    if (argc>1 && !strcmp(argv[1],"--methods-smoke")) {
        unsigned failures=methods_smoke();
        printf("S5LBOX-HLE-METHODS %s failures=%u\n",failures?"FAIL":"PASS",failures);
        return failures?1:0;
    }
    if (argc>1 && (!strcmp(argv[1],"--permissions-smoke") || !strcmp(argv[1],"--permissions-unavailable-smoke"))) {
        unsigned failures=permissions_smoke(!strcmp(argv[1],"--permissions-unavailable-smoke"));
        printf("S5LBOX-HLE-PERMISSIONS %s failures=%u\n",failures?"FAIL":"PASS",failures);
        return failures?1:0;
    }
    if (argc>1 && !strcmp(argv[1],"--provider-smoke")) {
        unsigned failures=provider_smoke();
        printf("S5LBOX-HLE-PROVIDER %s failures=%u\n",failures?"FAIL":"PASS",failures);
        return failures?1:0;
    }
    // Headless framework regression; normal visual/native runs skip this.
    if (argc>1 && !strcmp(argv[1],"--cancel-smoke")) {
        UIControl *control=[[UIControl alloc] init];
        CancelTarget *target=[[CancelTarget alloc] init];
        id touch=[[UITouch alloc] init],touches=[NSSet setWithObject:touch];
        [control addTarget:target action:@selector(ended:) forControlEvents:64];
        [control addTarget:target action:@selector(cancelled:) forControlEvents:256];
        [control touchesBegan:touches withEvent:0];
        unsigned failures=![control isTracking] || ![control isHighlighted];
        // Exercise guest ABI dispatch, not just Rust numeric conversions.
        NSNumber *wide=[NSNumber numberWithUnsignedLong:0xffffffffUL];
        failures += [wide unsignedLongValue]!=0xffffffffUL;
        failures += [wide unsignedLongLongValue]!=0xffffffffULL;
        failures += [wide longValue]!=-1;
        NSNumber *zero=[[NSNumber alloc] initWithUnsignedLong:0];
        failures += [zero unsignedLongValue]!=0;
        IMP numberMethod=[wide methodForSelector:@selector(unsignedLongValue)];
        // IMP is deliberately untyped; each call below uses the method's real ABI.
#if __has_warning("-Wcast-function-type-mismatch")
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wcast-function-type-mismatch"
#endif
        failures += ((unsigned long (*)(id,SEL))numberMethod)(wide,@selector(unsignedLongValue))!=0xffffffffUL;
        failures += numberMethod!=[NSNumber instanceMethodForSelector:@selector(unsignedLongValue)];
        IMP factory=[NSNumber methodForSelector:@selector(numberWithUnsignedLong:)];
        NSNumber *direct=((id (*)(id,SEL,unsigned long))factory)([NSNumber class],@selector(numberWithUnsignedLong:),42);
        failures += [direct unsignedLongValue]!=42;
        IMP action=[target methodForSelector:@selector(ended:)];
        ((void (*)(id,SEL,id))action)(target,@selector(ended:),0);
#if __has_warning("-Wcast-function-type-mismatch")
#pragma clang diagnostic pop
#endif
        failures += target->ended!=1;
        target->ended=0;
        failures += sel_getUid("setText:")!=sel_registerName("setText:");
        failures += sel_getUid("fixtureNewSelector:")!=sel_registerName("fixtureNewSelector:");
        NSBundle *main=[NSBundle mainBundle];
        NSArray *initialBundles=[NSBundle allBundles];
        failures += [initialBundles count]!=1 || ![initialBundles containsObject:main];
        id resourcePath=[[main bundlePath] stringByAppendingPathComponent:@"Fixture.bundle"];
        NSBundle *resource=[NSBundle bundleWithPath:resourcePath];
        failures += resource==0;
        failures += [NSBundle bundleWithPath:[main bundlePath]]!=main;
        failures += [NSBundle bundleForClass:[CancelTarget class]]!=main;
        failures += [NSBundle bundleWithPath:[resourcePath stringByAppendingPathComponent:@"."]]!=resource;
        failures += [NSBundle bundleWithPath:@"relative.bundle"]!=0;
        failures += [NSBundle bundleWithPath:@"/missing.bundle"]!=0;
        failures += ![[resource bundleIdentifier] isEqualToString:@"org.s5lbox.fixture.resources"];
        failures += [resource executablePath]!=0;
        failures += [resource pathForResource:@"Info" ofType:@"plist"]==0;
        NSBundle *framework=[NSBundle bundleWithPath:[[main bundlePath] stringByAppendingPathComponent:@"Fixture.framework"]];
        failures += framework==0;
        NSArray *allBundles=[NSBundle allBundles];
        failures += [allBundles count]!=2 || ![allBundles containsObject:main] || ![allBundles containsObject:resource];
        failures += [allBundles containsObject:framework];
        failures += [initialBundles count]!=1; // Enumeration is an immutable snapshot.
        id readError=0;
        NSURL *resourceURL=[NSURL fileURLWithPath:[resource pathForResource:@"Info" ofType:@"plist"]];
        NSData *resourceData=[NSData dataWithContentsOfURL:resourceURL options:1 error:&readError];
        failures += [resourceData length]==0 || readError!=0;
        failures += [NSData dataWithContentsOfFile:@"/missing-fixture" options:0 error:&readError]!=0;
        failures += [(NSError *)readError code]!=260;
        readError=0;
        failures += [NSData dataWithContentsOfURL:[NSURL URLWithString:@"fixture:unsupported"] options:0 error:&readError]!=0;
        failures += [(NSError *)readError code]!=262;
        failures += ![[(NSError *)readError domain] isEqualToString:@"NSCocoaErrorDomain"];
        const char *errorDescription=[[(NSError *)readError description] UTF8String];
        failures += !errorDescription || !strstr(errorDescription,"NSCocoaErrorDomain") || !strstr(errorDescription,"262");
        id errorInfo=[NSDictionary dictionaryWithObject:@"Fixture failure" forKey:@"NSLocalizedDescription"];
        failures += ![NSLocalizedDescriptionKey isEqualToString:@"NSLocalizedDescription"];
        failures += ![NSLocalizedFailureReasonErrorKey isEqualToString:@"NSLocalizedFailureReason"];
        NSError *customError=[NSError errorWithDomain:@"FixtureDomain" code:42 userInfo:errorInfo];
        failures += [customError userInfo]!=errorInfo;
        failures += ![[customError localizedDescription] isEqualToString:@"Fixture failure"];
        errorDescription=[[customError description] UTF8String];
        failures += !errorDescription || !strstr(errorDescription,"FixtureDomain") || !strstr(errorDescription,"42") || !strstr(errorDescription,"Fixture failure");
        // Toll-free families retain their ID across mutable subclasses.
        CFTypeID typeIDs[]={CFStringGetTypeID(),CFNumberGetTypeID(),CFBooleanGetTypeID(),
            CFArrayGetTypeID(),CFDictionaryGetTypeID(),CFDataGetTypeID(),CFDateGetTypeID(),
            CFURLGetTypeID(),CFSetGetTypeID(),CFNullGetTypeID(),CFCharacterSetGetTypeID(),
            CFLocaleGetTypeID(),CFTimeZoneGetTypeID(),CFRunLoopGetTypeID(),
            CFRunLoopTimerGetTypeID(),CFBundleGetTypeID(),CFUUIDGetTypeID(),CFErrorGetTypeID()};
        for(unsigned i=0;i<sizeof(typeIDs)/sizeof(*typeIDs);i++) {
            failures += typeIDs[i]==0;
            for(unsigned j=0;j<i;j++) failures += typeIDs[i]==typeIDs[j];
        }
        failures += CFGetTypeID(@"constant")!=CFStringGetTypeID();
        failures += CFGetTypeID([NSMutableString stringWithString:@"mutable"])!=CFStringGetTypeID();
        failures += CFGetTypeID([NSArray array])!=CFArrayGetTypeID();
        failures += CFGetTypeID([NSMutableArray array])!=CFArrayGetTypeID();
        failures += CFGetTypeID([NSDictionary dictionary])!=CFDictionaryGetTypeID();
        failures += CFGetTypeID([NSMutableDictionary dictionary])!=CFDictionaryGetTypeID();
        failures += CFGetTypeID(resourceData)!=CFDataGetTypeID();
        failures += CFGetTypeID(resourceURL)!=CFURLGetTypeID();
        failures += CFGetTypeID([NSDate date])!=CFDateGetTypeID();
        failures += CFGetTypeID([NSNull null])!=CFNullGetTypeID();
        failures += CFGetTypeID(touches)!=CFSetGetTypeID();
        failures += CFGetTypeID(readError)!=CFErrorGetTypeID();
        failures += CFGetTypeID(main)!=CFBundleGetTypeID();
        id uuid=CFUUIDCreate(0);
        failures += CFGetTypeID(uuid)!=CFUUIDGetTypeID();
        [uuid release];
        failures += CFGetTypeID(kCFBooleanTrue)!=CFBooleanGetTypeID();
        failures += CFGetTypeID(kCFBooleanFalse)!=CFBooleanGetTypeID();
        failures += CFGetTypeID([NSNumber numberWithBool:1])!=CFBooleanGetTypeID();
        failures += CFGetTypeID([NSNumber numberWithInt:1])!=CFNumberGetTypeID();
        failures += CFGetTypeID([NSNumber numberWithInt:0])!=CFNumberGetTypeID();
        failures += CFGetTypeID([NSNumber numberWithChar:1])!=CFNumberGetTypeID();
        // A running worker must observe cancellation and exit cooperatively.
        NSThread *worker=[[NSThread alloc] initWithTarget:target selector:@selector(worker:) object:0];
        failures += [worker isCancelled] || [worker isFinished];
        [worker start];
        for(unsigned i=0;i<1000 && !workerStarted;i++) [NSThread sleepForTimeInterval:0.001];
        failures += !workerStarted || [worker isCancelled];
        [worker cancel]; [worker cancel];
        for(unsigned i=0;i<1000 && ![worker isFinished];i++) [NSThread sleepForTimeInterval:0.001];
        failures += ![worker isCancelled] || !workerCancelled || ![worker isFinished];
        [worker release];
        ExitTarget *exiting=[[ExitTarget alloc] init];
        worker=[[NSThread alloc] initWithTarget:exiting selector:@selector(worker:) object:0];
        [exiting release];
        failures += [worker isExecuting];
        [worker start];
        failures += ![worker isExecuting];
        for(unsigned i=0;i<1000 && ![worker isFinished];i++) [NSThread sleepForTimeInterval:0.001];
        failures += ![worker isFinished] || [worker isExecuting];
        failures += exitWorkerReached!=1 || exitTargetReleased!=1;
        [worker release];
        // Releasing the caller's NSThread reference must not kill its worker.
        exiting=[[ExitTarget alloc] init];
        worker=[[NSThread alloc] initWithTarget:exiting selector:@selector(worker:) object:0];
        [exiting release]; [worker start]; [worker release];
        for(unsigned i=0;i<1000 && exitTargetReleased!=2;i++) [NSThread sleepForTimeInterval:0.001];
        failures += exitWorkerReached!=2 || exitTargetReleased!=2;
        // Image-only buttons used to retain a zero-size UIImageView. Exercise
        // image sizing, frame changes, mixed image/title layout and clearing.
        void *space=CGColorSpaceCreateDeviceRGB();
        void *bitmap=CGBitmapContextCreate(0,20,10,8,80,space,1);
        void *cgImage=CGBitmapContextCreateImage(bitmap);
        UIImage *buttonImage=[UIImage imageWithCGImage:cgImage];
        UITextField *decorated=[[UITextField alloc] initWithFrame:(CGRect){{0,0},{120,32}}];
        [decorated setBackground:buttonImage]; [decorated layoutSubviews];
        failures += [decorated background]!=buttonImage;
        [decorated setBackground:0];
        failures += [decorated background]!=0;
        [decorated release];
        UIButton *imageButton=[UIButton buttonWithType:0];
        [imageButton setFrame:(CGRect){{0,0},{120,44}}];
        [imageButton setImage:buttonImage forState:0];
        CGRect imageFrame=[[imageButton imageView] frame];
        failures += imageFrame.size.width!=20 || imageFrame.size.height!=10 || imageFrame.origin.x!=50 || imageFrame.origin.y!=17;
        [imageButton setFrame:(CGRect){{0,0},{200,60}}];
        imageFrame=[[imageButton imageView] frame];
        failures += imageFrame.origin.x!=90 || imageFrame.origin.y!=25;
        [imageButton setTitle:@"Open" forState:0];
        imageFrame=[[imageButton imageView] frame];
        CGRect titleFrame=[[imageButton titleLabel] frame];
        failures += titleFrame.size.width<=0 || imageFrame.origin.x+imageFrame.size.width>titleFrame.origin.x;
        [imageButton setImage:0 forState:0];
        imageFrame=[[imageButton imageView] frame];
        failures += imageFrame.size.width!=0 || [[imageButton titleLabel] frame].size.width!=200;
        CGImageRelease(cgImage); CGContextRelease(bitmap); CGColorSpaceRelease(space);
        failures += ![[main localizedStringForKey:@"fixture-key" value:0 table:0] isEqualToString:@"fixture-key"];
        NSIndexPath *path=[NSIndexPath indexPathForRow:4 inSection:2];
        failures += [path row]!=4 || [path section]!=2 || [path length]!=2;
        failures += [path indexAtPosition:2]!=0x7fffffffU;
        NSIndexPath *child=[path indexPathByAddingIndex:7];
        failures += [path length]!=2 || [child length]!=3;
        failures += ![[child indexPathByRemovingLastIndex] isEqual:path];
        failures += [path compare:child]!=-1;
        id book=ABAddressBookCreate();
        id people=ABAddressBookCopyArrayOfAllPeople(book), groups=ABAddressBookCopyArrayOfAllGroups(book);
        failures += !book || !people || !groups || ABAddressBookGetPersonCount(book)!=0;
        failures += ABAddressBookGetGroupCount(book)!=0 || ABAddressBookHasUnsavedChanges(book);
        failures += [people count]!=0 || [groups count]!=0;
        CFRelease(people); CFRelease(groups); CFRelease(book);
        ToolbarArchive *archive=[[ToolbarArchive alloc] init];
        UIView *body=[[UIView alloc] initWithFrame:(CGRect){{0,0},{320,44}}];
        UILabel *titleLabel=[[UILabel alloc] initWithFrame:(CGRect){{0,0},{160,44}}];
        [body addSubview:titleLabel];
        archive->values=[NSDictionary dictionaryWithObjectsAndKeys:body,@"UIContentView",
            titleLabel,@"UITextLabel",@"nib",@"UIReuseIdentifier",[NSArray arrayWithObject:body],@"UISubviews",0];
        UITableViewCell *archivedCell=[[UITableViewCell alloc] initWithCoder:archive];
        failures += [archivedCell contentView]!=body || [archivedCell textLabel]!=titleLabel;
        failures += [titleLabel superview]!=body || [body superview]!=archivedCell;
        [titleLabel release]; [body release]; [archive release]; [archivedCell release];
        TableSource *source=[[TableSource alloc] init];
        UITableView *table=[[UITableView alloc] initWithFrame:(CGRect){{0,0},{320,44}} style:0];
        [table setDataSource:source]; [table setDelegate:source]; [table reloadData];
        failures += [table numberOfSections]!=2 || [table numberOfRowsInSection:1]!=1000;
        failures += [table contentSize].height!=66000.0f;
        failures += [[table visibleCells] count]!=2 || source->created!=2;
        NSIndexPath *first=[NSIndexPath indexPathForRow:0 inSection:0];
        UITableViewCell *firstCell=[table cellForRowAtIndexPath:first];
        failures += ![[[firstCell textLabel] text] isEqualToString:@"row 0/0"];
        failures += [table cellForRowAtIndexPath:[NSIndexPath indexPathForRow:99 inSection:1]]!=0;
        failures += [table isEditing] || [table allowsSelectionDuringEditing];
        [table setEditing:1 animated:0];
        failures += ![table isEditing] || ![firstCell isEditing];
        // Scrolling thousands of rows must reuse cells, not instantiate every row.
        for (unsigned step=1;step<30;step++) [table setContentOffset:(CGPoint){0,step*44.0f}];
        failures += source->created>3 || [[table visibleCells] count]!=2;
        NSIndexPath *far=[NSIndexPath indexPathForRow:900 inSection:1];
        [table selectRowAtIndexPath:far animated:0 scrollPosition:1];
        failures += ![[table indexPathForSelectedRow] isEqual:far];
        failures += ![[table cellForRowAtIndexPath:far] isSelected];
        failures += source->selected!=0; // Programmatic selection has no delegate callback.
        [table deselectRowAtIndexPath:far animated:0];
        failures += [table indexPathForSelectedRow]!=0;
        [table setContentOffset:(CGPoint){0,0}];
        TableTouch *tableTouch=[[TableTouch alloc] init]; tableTouch->point=(CGPoint){10,10};
        id tableTouches=[NSSet setWithObject:tableTouch];
        failures += ![[table cellForRowAtIndexPath:first] isEditing];
        [table touchesBegan:tableTouches withEvent:0]; [table touchesEnded:tableTouches withEvent:0];
        failures += source->selected || [table indexPathForSelectedRow]!=0;
        [table setAllowsSelectionDuringEditing:1];
        [table touchesBegan:tableTouches withEvent:0]; [table touchesEnded:tableTouches withEvent:0];
        failures += source->selected!=1 || ![[table indexPathForSelectedRow] isEqual:first];
        [table touchesBegan:tableTouches withEvent:0]; [table touchesCancelled:tableTouches withEvent:0];
        [table touchesEnded:tableTouches withEvent:0]; failures += source->selected!=1;
        [table touchesBegan:tableTouches withEvent:0];
        tableTouch->previous=tableTouch->point; tableTouch->point=(CGPoint){10,-12};
        [table touchesMoved:tableTouches withEvent:0]; [table touchesEnded:tableTouches withEvent:0];
        failures += source->selected!=1;
        [table setEditing:0 animated:1];
        failures += [table isEditing] || [[table cellForRowAtIndexPath:first] isEditing];
        [table reloadData]; failures += [table indexPathForSelectedRow]!=0;
        [table release]; [source release];
        failures += ![[resource localizedStringForKey:@"fixture-key" value:0 table:0] isEqualToString:@"Resource value"];
        failures += ![[main localizedStringForKey:@"fixture-key" value:0 table:0] isEqualToString:@"fixture-key"];
        [control touchesCancelled:touches withEvent:0];
        failures += [control isTracking] || [control isHighlighted] || target->ended || target->cancelled!=1;
        [control touchesCancelled:touches withEvent:0]; // No duplicate action.
        failures += target->cancelled!=1;
        [control touchesBegan:touches withEvent:0];
        [control cancelTrackingWithEvent:0];
        failures += [control isTracking] || [control isHighlighted] || target->ended;
        printf("S5LBOX-HLE-CANCEL %s failures=%u\n",failures?"FAIL":"PASS",failures);
        fflush(stdout); return failures?1:0;
    }
    return UIApplicationMain(argc,argv,0,@"HLEVisualDelegate");
}
