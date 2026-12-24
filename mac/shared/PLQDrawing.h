#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>

#include "pcb_core.h"

NS_ASSUME_NONNULL_BEGIN

// An immutable layer from the Rust core.
@interface PLQDrawing : NSObject
@property(nonatomic, readonly) const PLQModel *handle;
@property(nonatomic, readonly) PLQModelView view;
// "Top copper  ·  62 × 40 mm  (2.441 × 1.575 in)"
@property(nonatomic, readonly) NSString *title;
// "120 pads  ·  35 lines"
@property(nonatomic, readonly) NSString *countDescription;
// What the user should know. Can be empty.
@property(nonatomic, readonly) NSString *note;
@property(nonatomic, readonly) NSArray<NSValue *> *tools;  // PLQTool

// Blocks. Returns nil when `cancelled` returned YES, or with an error. After
// `seconds` or `pieces`, it returns the part of the layer that is there.
+ (nullable instancetype)drawingWithContentsOfURL:(NSURL *)url
                                          seconds:(NSTimeInterval)seconds
                                           pieces:(size_t)pieces
                                        cancelled:(nullable BOOL (^)(void))cancelled
                                            error:(NSError **)error;
// A length in millimeters, in both units.
+ (NSString *)describeWidth:(double)width height:(double)height metric:(BOOL)metric;
// On a light background.
- (nullable CGImageRef)newThumbnailWithWidth:(uint32_t)width height:(uint32_t)height CF_RETURNS_RETAINED;
@end

NS_ASSUME_NONNULL_END
