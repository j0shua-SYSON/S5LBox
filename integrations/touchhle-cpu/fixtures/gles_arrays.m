/* SPDX-License-Identifier: MIT */
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
typedef unsigned int GLenum, GLuint;
typedef int GLint, GLsizei;
typedef struct { float x,y; } CGPoint;
typedef struct { float width,height; } CGSize;
typedef struct { CGPoint origin; CGSize size; } CGRect;
extern GLenum glGetError(void);
extern void glCompressedTexImage2D(GLenum,GLint,GLenum,GLsizei,GLsizei,GLint,GLsizei,const void *);
extern void glGetIntegerv(GLenum,GLint *);
extern void glGetPointerv(GLenum,void **);
extern unsigned char glIsEnabled(GLenum);
extern void glPointSizePointerOES(GLenum,GLsizei,const void *);
extern void glVertexPointer(GLint,GLenum,GLsizei,const void *);
extern void glColorPointer(GLint,GLenum,GLsizei,const void *);
extern void glNormalPointer(GLenum,GLsizei,const void *);
extern void glTexCoordPointer(GLint,GLenum,GLsizei,const void *);
extern void glActiveTexture(GLenum);
extern void glBindTexture(GLenum,GLuint);
extern void glGenTextures(GLsizei,GLuint *);
extern void glDeleteTextures(GLsizei,const GLuint *);
extern void glEnable(GLenum);
extern void glDisable(GLenum);
extern void glGetBooleanv(GLenum,unsigned char *);
extern void glColorMask(unsigned char,unsigned char,unsigned char,unsigned char);
extern void glClientActiveTexture(GLenum);
extern void glEnableClientState(GLenum);
extern void glDisableClientState(GLenum);
extern void glDrawArrays(GLenum,GLint,GLsizei);
extern void glDrawElements(GLenum,GLsizei,GLenum,const void *);
extern void glGenBuffers(GLsizei,GLuint *);
extern void glBindBuffer(GLenum,GLuint);
extern void glBufferData(GLenum,int,const void *,GLenum);
extern void glDeleteBuffers(GLsizei,const GLuint *);
extern void *glMapBufferOES(GLenum,GLenum);
extern unsigned char glUnmapBufferOES(GLenum);
extern void glGetBufferPointervOES(GLenum,GLenum,void **);
extern void glGenFramebuffersOES(GLsizei,GLuint *);
extern void glDeleteFramebuffersOES(GLsizei,const GLuint *);
extern void glRenderbufferStorageMultisampleAPPLE(GLenum,GLsizei,GLenum,GLsizei,GLsizei);
extern void glResolveMultisampleFramebufferAPPLE(void);
extern void glDiscardFramebufferEXT(GLenum,GLsizei,const GLenum *);
extern void glBindFramebufferOES(GLenum,GLuint);
extern void glGenRenderbuffersOES(GLsizei,GLuint *);
extern void glDeleteRenderbuffersOES(GLsizei,const GLuint *);
extern void glBindRenderbufferOES(GLenum,GLuint);
extern void glRenderbufferStorageOES(GLenum,GLenum,GLsizei,GLsizei);
extern void glFramebufferRenderbufferOES(GLenum,GLenum,GLenum,GLuint);
extern GLenum glCheckFramebufferStatusOES(GLenum);
extern void glViewport(GLint,GLint,GLsizei,GLsizei);
extern void glClearColor(float,float,float,float);
extern void glColor4f(float,float,float,float);
extern void glClear(GLenum);
extern void glReadPixels(GLint,GLint,GLsizei,GLsizei,GLenum,GLenum,void *);
__attribute__((objc_root_class)) @interface NSObject { Class isa; }
+ (id)alloc; + (id)new; + (Class)class; - (void)release;
@end
@interface NSAutoreleasePool : NSObject @end
@interface EAGLContext : NSObject
- (id)initWithAPI:(unsigned)api;
+ (signed char)setCurrentContext:(id)context;
- (signed char)renderbufferStorage:(unsigned)target fromDrawable:(id)drawable;
- (signed char)presentRenderbuffer:(unsigned)target;
@end
@interface UIView : NSObject
- (id)initWithFrame:(CGRect)frame; - (id)layer; - (void)addSubview:(id)view;
- (void)setHidden:(signed char)hidden;
@end
@interface UIWindow : UIView
- (void)makeKeyAndVisible;
@end
@interface CAEAGLLayer : NSObject @end
@interface RenderView : UIView @end
@implementation RenderView
+ (Class)layerClass { return [CAEAGLLayer class]; }
@end
enum { VERTEX=0x8074,NORMAL=0x8075,COLOR=0x8076,TEXCOORD=0x8078,
    VERTEX_POINTER=0x808e,TEXCOORD_POINTER=0x8092,ARRAY_BUFFER=0x8892,
    ARRAY_BINDING=0x8894,CLIENT_TEXTURE=0x84e1,TEXTURE0=0x84c0,TEXTURE1=0x84c1,
    FLOAT=0x1406,UNSIGNED_BYTE=0x1401,TRIANGLES=4 };
static unsigned failures;
#define CHECK(x) do { if (!(x)) { printf("FAIL line %d: %s\n",__LINE__,#x); failures++; } } while (0)
static void red_pixel(void) {
    unsigned char pixel[4]={0};
    glReadPixels(32,32,1,1,0x1908,UNSIGNED_BYTE,pixel);
    CHECK(pixel[0]>200 && pixel[1]<5 && pixel[2]<5 && pixel[3]>200);
    CHECK(glGetError()==0);
}
static void point_arrays(void) {
    enum { POINTS=0, FIXED=0x140c, SIZES=0x8b9c, SIZE_TYPE=0x898a,
           STRIDE=0x898b, POINTER=0x898c, BINDING=0x8b9f };
    float vertices[]={-0.5f,0, 0.5f,0};
    float sizes[]={2,0, 10,0};
    GLint n=-1;
    void *ptr=(void *)1;
    CHECK(!glIsEnabled(SIZES));
    glGetPointerv(POINTER,&ptr); CHECK(ptr==NULL);
    glGetIntegerv(SIZE_TYPE,&n); CHECK(n==FLOAT);
    glVertexPointer(2,FLOAT,0,vertices);
    glPointSizePointerOES(FLOAT,8,sizes);
    glPointSizePointerOES(UNSIGNED_BYTE,8,NULL); CHECK(glGetError()==0x0500);
    glPointSizePointerOES(FLOAT,-1,NULL); CHECK(glGetError()==0x0501);
    glGetPointerv(POINTER,&ptr); CHECK(ptr==sizes);
    glGetIntegerv(STRIDE,&n); CHECK(n==8);
    glGetIntegerv(BINDING,&n); CHECK(n==0);
    glEnableClientState(SIZES);
    CHECK(glIsEnabled(SIZES));
    glClear(0x4000); glDrawArrays(POINTS,0,2);
    unsigned char pixel[4]={0};
    glReadPixels(19,32,1,1,0x1908,UNSIGNED_BYTE,pixel); CHECK(pixel[0]<5);
    glReadPixels(51,32,1,1,0x1908,UNSIGNED_BYTE,pixel); CHECK(pixel[0]>200);
    // Changing ARRAY_BUFFER after specifying the pointer must not change
    // which buffer supplies point sizes. Test a nonzero offset and indices.
    GLuint buffer=0;
    glGenBuffers(1,&buffer); glBindBuffer(ARRAY_BUFFER,buffer);
    const int fixed[]={0,10<<16,2<<16};
    glBufferData(ARRAY_BUFFER,sizeof(fixed),fixed,0x88e4);
    glPointSizePointerOES(FIXED,0,(const void *)4);
    glBindBuffer(ARRAY_BUFFER,0);
    glGetIntegerv(BINDING,&n); CHECK(n==(int)buffer);
    glGetPointerv(POINTER,&ptr); CHECK(ptr==(void *)4);
    glGetIntegerv(SIZE_TYPE,&n); CHECK(n==FIXED);
    const unsigned char order[]={1,0};
    glClear(0x4000); glDrawElements(POINTS,2,UNSIGNED_BYTE,order);
    glGetIntegerv(ARRAY_BINDING,&n); CHECK(n==0);
    glReadPixels(19,32,1,1,0x1908,UNSIGNED_BYTE,pixel); CHECK(pixel[0]>200);
    glReadPixels(51,32,1,1,0x1908,UNSIGNED_BYTE,pixel); CHECK(pixel[0]<5);
    glDisableClientState(SIZES); glDeleteBuffers(1,&buffer);
    CHECK(!glIsEnabled(SIZES) && glGetError()==0);
}
static void multisample(GLuint target,GLuint destination) {
    GLint samples=0;
    glGetIntegerv(0x8d57,&samples);
    CHECK(samples>=1 && glGetError()==0);
    if (samples<2) return;
    GLuint source=0,buffer=0;
    glGenFramebuffersOES(1,&source); glBindFramebufferOES(0x8d40,source);
    glGenRenderbuffersOES(1,&buffer); glBindRenderbufferOES(0x8d41,buffer);
    glRenderbufferStorageMultisampleAPPLE(0x8d41,samples<4?samples:4,0x8058,64,64);
    glFramebufferRenderbufferOES(0x8d40,0x8ce0,0x8d41,buffer);
    CHECK(glCheckFramebufferStatusOES(0x8d40)==0x8cd5);
    // The resolve covers the attachment even with a much smaller viewport.
    glViewport(0,0,8,8);
    glClearColor(1,0,0,1); glClear(0x4000);
    glBindRenderbufferOES(0x8d41,destination);
    glBindFramebufferOES(0x8ca8,source);
    glBindFramebufferOES(0x8ca9,target);
    glResolveMultisampleFramebufferAPPLE();
    GLint bound=0;
    glGetIntegerv(0x8caa,&bound); CHECK(bound==(GLint)source);
    glGetIntegerv(0x8ca6,&bound); CHECK(bound==(GLint)target);
    glGetIntegerv(0x8ca7,&bound); CHECK(bound==(GLint)destination);
    glBindFramebufferOES(0x8d40,source);
    const GLenum color=0x8ce0;
    glDiscardFramebufferEXT(0x8d40,1,&color);
    glBindFramebufferOES(0x8d40,target);
    red_pixel();
    glDeleteFramebuffersOES(1,&source);
    glDeleteRenderbuffersOES(1,&buffer);
}
int main(void) {
    setbuf(stdout,NULL);
    NSAutoreleasePool *pool=[NSAutoreleasePool new];
    EAGLContext *context=[[EAGLContext alloc] initWithAPI:1];
    CHECK(context && [EAGLContext setCurrentContext:context]);
    GLuint framebuffer=0,renderbuffer=0;
    glGenFramebuffersOES(1,&framebuffer); glBindFramebufferOES(0x8d40,framebuffer);
    glGenRenderbuffersOES(1,&renderbuffer); glBindRenderbufferOES(0x8d41,renderbuffer);
    glRenderbufferStorageOES(0x8d41,0x8058,64,64);
    glFramebufferRenderbufferOES(0x8d40,0x8ce0,0x8d41,renderbuffer);
    CHECK(glCheckFramebufferStatusOES(0x8d40)==0x8cd5);
    multisample(framebuffer,renderbuffer);
    glViewport(0,0,64,64); glClearColor(0,0,0,1); glColor4f(1,0,0,1);
    const void *unused=(const void *)(uintptr_t)0x60000000;
    // A rejected extension probe must leave the context usable for fallback.
    glCompressedTexImage2D(0x0de1,0,0x8c92,4,4,0,8,NULL);
    CHECK(glGetError()==0x0500 && glGetError()==0);
    glCompressedTexImage2D(0x0de1,0,0x8c02,8,8,0,-1,NULL);
    CHECK(glGetError()==0x0501 && glGetError()==0);
    glVertexPointer(3,FLOAT,0,unused);
    glNormalPointer(FLOAT,0,unused);
    glColorPointer(4,FLOAT,0,unused);
    glTexCoordPointer(2,FLOAT,0,unused);
    void *returned=NULL; glGetPointerv(VERTEX_POINTER,&returned);
    CHECK(returned==unused && glGetError()==0);
    glGetPointerv(0xffff,&returned);
    CHECK(glGetError()==0x0500 && returned==unused);
    glEnableClientState(VERTEX);
    glDrawArrays(TRIANGLES,0,0);
    glDrawElements(TRIANGLES,0,UNSIGNED_BYTE,unused);
    CHECK(glGetError()==0);
    glDrawArrays(TRIANGLES,0,-1); CHECK(glGetError()==0x0501);
    glDrawArrays(0xffff,0,3); CHECK(glGetError()==0x0500);
    glDrawElements(TRIANGLES,3,FLOAT,unused); CHECK(glGetError()==0x0500);
    CHECK(glGetError()==0);
    point_arrays();
    float vertices[]={-1,-1,0, 1,-1,0, 0,1,0};
    glVertexPointer(3,FLOAT,0,vertices);
    // Invalid setters must preserve the last valid pointer and its metadata.
    glVertexPointer(1,FLOAT,0,unused);
    CHECK(glGetError()==0x0501);
    glGetPointerv(VERTEX_POINTER,&returned); CHECK(returned==vertices);
    glClear(0x4000); glDrawArrays(TRIANGLES,0,3); red_pixel();
    // Texture-coordinate arrays are per client texture unit.
    float texcoords[]={0,0,1,0,0,1};
    glClientActiveTexture(TEXTURE1);
    glTexCoordPointer(2,FLOAT,0,texcoords); glEnableClientState(TEXCOORD);
    glClientActiveTexture(TEXTURE0);
    glGetPointerv(TEXCOORD_POINTER,&returned); CHECK(returned==unused);
    unsigned char indices[]={0,1,2};
    glClear(0x4000); glDrawElements(TRIANGLES,3,UNSIGNED_BYTE,indices); red_pixel();
    GLint active=0; glGetIntegerv(CLIENT_TEXTURE,&active); CHECK(active==TEXTURE0);
    int32_t fixed_vertices[]={-65536,-65536,0,65536,-65536,0,0,65536,0};
    glVertexPointer(3,0x140c,0,fixed_vertices);
    glClear(0x4000); glDrawArrays(TRIANGLES,0,3); red_pixel();
    glGetPointerv(VERTEX_POINTER,&returned); CHECK(returned==fixed_vertices);
    // Refreshing client arrays cannot change the caller's VBO binding or turn
    // a VBO offset into a guest memory access.
    GLuint buffer=0; glGenBuffers(1,&buffer); glBindBuffer(ARRAY_BUFFER,buffer);
    glBufferData(ARRAY_BUFFER,sizeof(vertices),NULL,0x88e4);
    // Mappings belong to buffer objects. The client's vertex pointer still
    // points at ordinary memory, and is independent of both bindings.
    enum {MAP_POINTER=0x88bd, WRITE_ONLY=0x88b9, INDEX_BUFFER=0x8893};
    returned=vertices;
    glGetBufferPointervOES(ARRAY_BUFFER,MAP_POINTER,&returned);
    CHECK(returned==NULL && glGetError()==0);
    void *mapped=glMapBufferOES(ARRAY_BUFFER,WRITE_ONLY);
    CHECK(mapped && glGetError()==0);
    if (!mapped) return 1;
    memcpy(mapped,vertices,sizeof(vertices));
    GLuint second=0; glGenBuffers(1,&second);
    glBindBuffer(ARRAY_BUFFER,second);
    glBufferData(ARRAY_BUFFER,sizeof(indices),NULL,0x88e8);
    void *mappedIndices=glMapBufferOES(ARRAY_BUFFER,WRITE_ONLY);
    CHECK(mappedIndices && mappedIndices!=mapped && glGetError()==0);
    if (!mappedIndices) return 1;
    memcpy(mappedIndices,indices,sizeof(indices));
    glBindBuffer(ARRAY_BUFFER,buffer);
    glBindBuffer(INDEX_BUFFER,second);
    glGetBufferPointervOES(ARRAY_BUFFER,MAP_POINTER,&returned); CHECK(returned==mapped);
    glGetBufferPointervOES(INDEX_BUFFER,MAP_POINTER,&returned); CHECK(returned==mappedIndices);
    glGetBufferPointervOES(ARRAY_BUFFER,0x88bc,&returned);
    CHECK(glGetError()==0x0500 && returned==mappedIndices);
    CHECK(!glMapBufferOES(ARRAY_BUFFER,WRITE_ONLY) && glGetError()==0x0502);
    CHECK(glUnmapBufferOES(INDEX_BUFFER) && glUnmapBufferOES(ARRAY_BUFFER));
    glGetBufferPointervOES(ARRAY_BUFFER,MAP_POINTER,&returned);
    CHECK(returned==NULL && glGetError()==0);
    glVertexPointer(3,FLOAT,0,NULL);
    glClear(0x4000); glDrawElements(TRIANGLES,3,UNSIGNED_BYTE,NULL); red_pixel();
    glBindBuffer(INDEX_BUFFER,0);
    glDeleteBuffers(1,&second);
    glVertexPointer(3,FLOAT,0,NULL);
    glClear(0x4000); glDrawArrays(TRIANGLES,0,3); red_pixel();
    GLint binding=0; glGetIntegerv(ARRAY_BINDING,&binding); CHECK(binding==(GLint)buffer);
    glGetPointerv(VERTEX_POINTER,&returned); CHECK(returned==NULL);
    glBindBuffer(ARRAY_BUFFER,0); glVertexPointer(3,FLOAT,0,vertices);
    glDeleteBuffers(1,&buffer);
    EAGLContext *other=[[EAGLContext alloc] initWithAPI:1];
    CHECK([EAGLContext setCurrentContext:other]);
    glGetPointerv(VERTEX_POINTER,&returned); CHECK(returned==NULL);
    CHECK([EAGLContext setCurrentContext:context]);
    glGetPointerv(VERTEX_POINTER,&returned); CHECK(returned==vertices);
    glClear(0x4000); glDrawArrays(TRIANGLES,0,3); red_pixel();
    // A paused fullscreen renderer must survive a covering window even when
    // another EAGLContext is current. Snapshotting cannot alter guest bindings.
    CGRect screen={{0,0},{320,480}};
    UIWindow *base=[[UIWindow alloc] initWithFrame:screen];
    RenderView *view=[[RenderView alloc] initWithFrame:screen];
    [base addSubview:view]; [base makeKeyAndVisible];
    CHECK([context renderbufferStorage:0x8d41 fromDrawable:[view layer]]);
    glViewport(0,0,320,480); glClearColor(1,0,0,1); glClear(0x4000);
    // The image and array selectors are independent. Preserve both, the
    // bindings, and the enabled secondary stage across a full-screen present.
    enum { ACTIVE=0x84e0, TEX2D=0x0de1, BIND2D=0x8069, COLOR_MASK=0x0c23 };
    GLuint textures[2]={0}; glGenTextures(2,textures);
    glActiveTexture(TEXTURE0); glBindTexture(TEX2D,textures[0]); glDisable(TEX2D);
    glClientActiveTexture(TEXTURE0); glDisableClientState(TEXCOORD);
    glActiveTexture(TEXTURE1); glBindTexture(TEX2D,textures[1]); glEnable(TEX2D);
    glClientActiveTexture(TEXTURE1); glEnableClientState(TEXCOORD);
    glTexCoordPointer(2,FLOAT,0,texcoords);
    glClientActiveTexture(TEXTURE0);
    glColorMask(0,1,0,1);
    CHECK([context presentRenderbuffer:0x8d41]);
    glGetIntegerv(ACTIVE,&active); CHECK(active==TEXTURE1);
    glGetIntegerv(CLIENT_TEXTURE,&active); CHECK(active==TEXTURE0);
    CHECK(glIsEnabled(TEX2D) && !glIsEnabled(TEXCOORD));
    glGetIntegerv(BIND2D,&binding); CHECK(binding==(GLint)textures[1]);
    unsigned char mask[4]={0}; glGetBooleanv(COLOR_MASK,mask);
    CHECK(!mask[0] && mask[1] && !mask[2] && mask[3]); glColorMask(1,1,1,1);
    glActiveTexture(TEXTURE0);
    glGetIntegerv(BIND2D,&binding); CHECK(binding==(GLint)textures[0] && !glIsEnabled(TEX2D));
    glClientActiveTexture(TEXTURE1);
    glGetPointerv(TEXCOORD_POINTER,&returned); CHECK(returned==texcoords && glIsEnabled(TEXCOORD));
    CHECK([context presentRenderbuffer:0x8d41]);
    glGetIntegerv(ACTIVE,&active); CHECK(active==TEXTURE0);
    glGetIntegerv(CLIENT_TEXTURE,&active); CHECK(active==TEXTURE1);
    glDisableClientState(TEXCOORD); glClientActiveTexture(TEXTURE0);
    glActiveTexture(TEXTURE1); CHECK(glIsEnabled(TEX2D)); glDisable(TEX2D);
    glActiveTexture(TEXTURE0); glDeleteTextures(2,textures);
    CHECK(glGetError()==0);
    CHECK([EAGLContext setCurrentContext:other]);
    UIWindow *overlay=[[UIWindow alloc] initWithFrame:screen];
    [overlay makeKeyAndVisible];
    glGetIntegerv(0x8ca7,&binding); CHECK(binding==0);
    CHECK([EAGLContext setCurrentContext:context]);
    glGetIntegerv(0x8ca7,&binding); CHECK(binding==(GLint)renderbuffer);
    glGetIntegerv(0x8ca6,&binding); CHECK(binding==(GLint)framebuffer);
    red_pixel();
    [overlay setHidden:1];
    CHECK([context presentRenderbuffer:0x8d41]);
    glDeleteRenderbuffersOES(1,&renderbuffer);
    [overlay makeKeyAndVisible]; // Deleted buffers must not be captured.
    CHECK(glGetError()==0);
    [overlay release]; [view release]; [base release];
    [EAGLContext setCurrentContext:0]; [other release]; [context release];
    printf("S5LBOX-HLE-GLES-ARRAYS %s failures=%u\n",failures?"FAIL":"PASS",failures);
    [pool release]; return failures?1:0;
}
