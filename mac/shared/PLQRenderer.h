#import <Metal/Metal.h>

#import "PLQDrawing.h"

NS_ASSUME_NONNULL_BEGIN

extern const MTLPixelFormat PLQColorFormat, PLQDepthFormat;
extern const NSUInteger PLQSampleCount;

// Draws a layer with Metal.
@interface PLQRenderer : NSObject
@property(nonatomic) BOOL dark;
@property(nonatomic, readonly) MTLClearColor background;

// Can be called on any thread. Returns nil when the graphics memory is full.
- (nullable instancetype)initWithDrawing:(PLQDrawing *)drawing device:(id<MTLDevice>)device;
// `size` in pixels, `scale` in pixels per point.
- (void)drawInPass:(MTLRenderPassDescriptor *)pass
             queue:(id<MTLCommandQueue>)queue
            camera:(const PLQCameraState &)camera
              size:(CGSize)size
             scale:(CGFloat)scale
           present:(nullable id<MTLDrawable>)drawable;
- (nullable CGImageRef)newImageWithQueue:(id<MTLCommandQueue>)queue
                                  camera:(const PLQCameraState &)camera
                                    size:(CGSize)size
                                   scale:(CGFloat)scale CF_RETURNS_RETAINED;
@end

NS_ASSUME_NONNULL_END
