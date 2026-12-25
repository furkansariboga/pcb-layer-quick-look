#import "PLQRenderer.h"

#import <simd/simd.h>

const MTLPixelFormat PLQColorFormat = MTLPixelFormatBGRA8Unorm, PLQDepthFormat = MTLPixelFormatDepth32Float;
const NSUInteger PLQSampleCount = 4;

// Compiled when the first layer is shown. This way the build needs no Metal
// compiler, and one source works on every macOS version and graphics card.
static NSString *const kShaders = @R"(
#include <metal_stdlib>
using namespace metal;

struct Uniforms {
    float2 target;  // what is in the middle of the picture, in millimeters
    float2 size;    // of the picture, in pixels
    float scale;    // pixels per millimeter
    float orders;
};
struct Capsule { packed_float2 a, b; float radius, inner; uint tag; };
struct Vertex { packed_float2 position; uint tag; };

// Pixels from the top left corner.
static float2 place(float2 p, constant Uniforms &u) { return u.size * 0.5 + (p - u.target) * u.scale * float2(1, -1); }
// What comes later in the file is nearer, so it covers what was there. Clear
// things are painted in the color of the background.
static float4 position(float2 pixel, uint tag, constant Uniforms &u) {
    float depth = (u.orders - float(tag >> 8)) / (u.orders + 1);
    return float4((pixel / u.size * 2 - 1) * float2(1, -1), depth, 1);
}

struct Round {
    float4 position [[position]];
    float4 color [[flat]];
    float2 a [[flat]], b [[flat]];
    float2 radii [[flat]];
};
// A rectangle around each line or disc. The fragments find the exact edge, so
// that it is round at every size.
vertex Round round_vertex(uint corner [[vertex_id]], uint i [[instance_id]], device const Capsule *capsules [[buffer(0)]],
                          constant Uniforms &u [[buffer(1)]], device const uchar4 *palette [[buffer(2)]]) {
    device const Capsule &c = capsules[i];
    Round out;
    out.a = place(float2(c.a), u);
    out.b = place(float2(c.b), u);
    // The thinnest lines stay visible.
    float radius = (c.tag & 255) == 255 ? c.radius * u.scale : max(c.radius * u.scale, 0.6);
    // A hairline: the middle of something that is painted by itself, unless it
    // is thinner than a pixel.
    bool hairline = c.radius == 0 && c.inner > 0;
    if (hairline && c.inner * u.scale >= 1.2) {
        out.position = float4(2, 2, 2, 1);  // outside the picture
        out.color = 0;
        out.radii = 0;
        return out;
    }
    out.radii = float2(radius, hairline ? 0 : c.inner * u.scale);
    float2 v = out.b - out.a;
    float l = length(v);
    v = l > 1e-6 ? v / l : float2(1, 0);
    float2 side = float2(-v.y, v.x) * (corner & 1 ? 1 : -1), end = v * (corner & 2 ? 1 : -1);
    out.position = position((corner & 2 ? out.b : out.a) + (side + end) * (radius + 1), c.tag, u);
    out.color = float4(palette[c.tag & 255]) / 255;
    return out;
}
struct Covered {
    float4 color [[color(0)]];
    uint mask [[sample_mask]];
};
fragment Covered round_fragment(Round in [[stage_in]]) {
    float2 v = in.b - in.a;
    float square = dot(v, v);
    uint mask = 0;
    for (uint i = 0; i < SAMPLES; ++i) {
        float2 p = in.position.xy - 0.5 + get_sample_position(i) - in.a;
        float t = square > 0 ? saturate(dot(p, v) / square) : 0;
        float d = length(p - v * t);
        if (d <= in.radii.x && d >= in.radii.y) mask |= 1u << i;
    }
    if (mask == 0) discard_fragment();
    return {in.color, mask};
}

struct Flat {
    float4 position [[position]];
    float4 color [[flat]];
};
vertex Flat area_vertex(uint i [[vertex_id]], device const Vertex *vertices [[buffer(0)]], constant Uniforms &u [[buffer(1)]],
                        device const uchar4 *palette [[buffer(2)]]) {
    device const Vertex &v = vertices[i];
    return {position(place(float2(v.position), u), v.tag, u), float4(palette[v.tag & 255]) / 255};
}
fragment float4 area_fragment(Flat in [[stage_in]]) { return in.color; }
)";

namespace {
struct Uniforms {
    simd_float2 target, size;
    float scale, orders;
};
}  // namespace

@implementation PLQRenderer {
    PLQDrawing *_drawing;
    id<MTLDevice> _device;
    id<MTLRenderPipelineState> _rounds, _areas;
    id<MTLDepthStencilState> _depth;
    MTLClearColor _backgrounds[2];
    id<MTLBuffer> _capsules, _vertices, _indices, _palettes[2];
}

static id<MTLRenderPipelineState> pipeline(id<MTLDevice> device, NSString *vertex, NSString *fragment) {
    static NSCache<NSString *, id> *known;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ known = [[NSCache alloc] init]; });
    NSString *key = [NSString stringWithFormat:@"%llu %@ %@", device.registryID, vertex, fragment];
    @synchronized(known) {
        id<MTLRenderPipelineState> state = [known objectForKey:key];
        if (state) return state;
        NSString *libraryKey = [NSString stringWithFormat:@"%llu", device.registryID];
        id<MTLLibrary> library = [known objectForKey:libraryKey];
        NSError *error = nil;
        if (!library) library = [device newLibraryWithSource:[kShaders stringByReplacingOccurrencesOfString:@"SAMPLES" withString:@(PLQSampleCount).stringValue] options:nil error:&error];
        if (!library) {
            NSLog(@"PCB Layer Quick Look: %@", error.localizedDescription);
            return nil;
        }
        [known setObject:library forKey:libraryKey];
        MTLRenderPipelineDescriptor *d = [[MTLRenderPipelineDescriptor alloc] init];
        d.vertexFunction = [library newFunctionWithName:vertex];
        d.fragmentFunction = [library newFunctionWithName:fragment];
        d.colorAttachments[0].pixelFormat = PLQColorFormat;
        d.depthAttachmentPixelFormat = PLQDepthFormat;
        d.sampleCount = PLQSampleCount;
        state = [device newRenderPipelineStateWithDescriptor:d error:&error];
        if (state) [known setObject:state forKey:key];
        else NSLog(@"PCB Layer Quick Look: %@", error.localizedDescription);
        return state;
    }
}

- (instancetype)initWithDrawing:(PLQDrawing *)drawing device:(id<MTLDevice>)device {
    if (!(self = [super init])) return nil;
    _drawing = drawing;
    _device = device;
    _rounds = pipeline(device, @"round_vertex", @"round_fragment");
    _areas = pipeline(device, @"area_vertex", @"area_fragment");
    PLQModelView v = drawing.view;
    MTLDepthStencilDescriptor *d = [[MTLDepthStencilDescriptor alloc] init];
    d.depthCompareFunction = MTLCompareFunctionLessEqual;
    d.depthWriteEnabled = YES;
    _depth = [device newDepthStencilStateWithDescriptor:d];
    __block BOOL ok = _rounds && _areas && _depth;
    id<MTLBuffer> (^buffer)(const void *, size_t) = ^id<MTLBuffer>(const void *bytes, size_t length) {
        if (length == 0) return nil;
        id<MTLBuffer> b = length <= device.maxBufferLength ? [device newBufferWithBytes:bytes length:length options:MTLResourceStorageModeShared] : nil;
        if (!b) ok = NO;
        return b;
    };
    _capsules = buffer(v.capsules, v.capsuleCount * sizeof(PLQCapsule));
    _vertices = buffer(v.vertices, v.vertexCount * sizeof(PLQVertex));
    _indices = buffer(v.indices, v.indexCount * sizeof(uint32_t));
    for (int dark = 0; dark < 2; ++dark) {
        uint8_t colors[1024];
        plq_model_palette(drawing.handle, dark, colors);
        _palettes[dark] = buffer(colors, sizeof colors);
        _backgrounds[dark] = MTLClearColorMake(colors[1020] / 255.0, colors[1021] / 255.0, colors[1022] / 255.0, 1);
    }
    return ok ? self : nil;
}

- (MTLClearColor)background { return _backgrounds[_dark ? 1 : 0]; }

- (void)drawInPass:(MTLRenderPassDescriptor *)pass
             queue:(id<MTLCommandQueue>)queue
            camera:(const PLQCameraState &)camera
              size:(CGSize)size
             scale:(CGFloat)scale
           present:(id<MTLDrawable>)drawable {
    PLQModelView v = _drawing.view;
    Uniforms u;
    u.target = simd_make_float2((float)camera.target[0], (float)camera.target[1]);
    u.size = simd_make_float2((float)size.width, (float)size.height);
    u.scale = (float)(camera.pointsPerMM * scale);
    u.orders = (float)v.orderCount;

    id<MTLCommandBuffer> commands = [queue commandBuffer];
    id<MTLRenderCommandEncoder> encoder = [commands renderCommandEncoderWithDescriptor:pass];
    [encoder setDepthStencilState:_depth];
    [encoder setVertexBytes:&u length:sizeof u atIndex:1];
    [encoder setVertexBuffer:_palettes[_dark ? 1 : 0] offset:0 atIndex:2];
    if (v.capsuleCount) {
        [encoder setRenderPipelineState:_rounds];
        [encoder setVertexBuffer:_capsules offset:0 atIndex:0];
        [encoder drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0 vertexCount:4 instanceCount:v.capsuleCount];
    }
    if (v.indexCount) {
        [encoder setRenderPipelineState:_areas];
        [encoder setVertexBuffer:_vertices offset:0 atIndex:0];
        [encoder drawIndexedPrimitives:MTLPrimitiveTypeTriangle indexCount:v.indexCount indexType:MTLIndexTypeUInt32
                           indexBuffer:_indices indexBufferOffset:0];
    }
    [encoder endEncoding];
    if (drawable) [commands presentDrawable:drawable];
    [commands commit];
    if (!drawable) [commands waitUntilCompleted];
}

- (CGImageRef)newImageWithQueue:(id<MTLCommandQueue>)queue camera:(const PLQCameraState &)camera size:(CGSize)size scale:(CGFloat)scale {
    NSUInteger w = (NSUInteger)size.width, h = (NSUInteger)size.height;
    if (w == 0 || h == 0) return nil;
    id<MTLTexture> (^texture)(MTLPixelFormat, NSUInteger) = ^(MTLPixelFormat format, NSUInteger samples) {
        MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:format width:w height:h mipmapped:NO];
        d.usage = MTLTextureUsageRenderTarget;
        d.storageMode = MTLStorageModePrivate;
        d.sampleCount = samples;
        if (samples > 1) d.textureType = MTLTextureType2DMultisample;
        return [self->_device newTextureWithDescriptor:d];
    };
    id<MTLTexture> result = texture(PLQColorFormat, 1);
    MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
    pass.colorAttachments[0].texture = texture(PLQColorFormat, PLQSampleCount);
    pass.colorAttachments[0].resolveTexture = result;
    pass.colorAttachments[0].loadAction = MTLLoadActionClear;
    pass.colorAttachments[0].storeAction = MTLStoreActionMultisampleResolve;
    pass.colorAttachments[0].clearColor = self.background;
    pass.depthAttachment.texture = texture(PLQDepthFormat, PLQSampleCount);
    pass.depthAttachment.loadAction = MTLLoadActionClear;
    pass.depthAttachment.storeAction = MTLStoreActionDontCare;
    pass.depthAttachment.clearDepth = 1;
    [self drawInPass:pass queue:queue camera:camera size:size scale:scale present:nil];

    id<MTLBuffer> bytes = [_device newBufferWithLength:w * h * 4 options:MTLResourceStorageModeShared];
    if (!bytes || !result) return nil;
    id<MTLCommandBuffer> commands = [queue commandBuffer];
    id<MTLBlitCommandEncoder> copy = [commands blitCommandEncoder];
    [copy copyFromTexture:result sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0) sourceSize:MTLSizeMake(w, h, 1)
                 toBuffer:bytes destinationOffset:0 destinationBytesPerRow:w * 4 destinationBytesPerImage:w * h * 4];
    [copy endEncoding];
    [commands commit];
    [commands waitUntilCompleted];
    CGDataProviderRef provider = CGDataProviderCreateWithCFData((__bridge CFDataRef)[NSData dataWithBytes:bytes.contents length:w * h * 4]);
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef image = CGImageCreate(w, h, 8, 32, w * 4, space, (CGBitmapInfo)kCGImageAlphaNoneSkipFirst | kCGBitmapByteOrder32Little,
                                     provider, nullptr, true, kCGRenderingIntentDefault);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    return image;
}

@end
