// Shows how the viewer draws a file, without a window:
//
//   render-drawing <file> <out.png> [light|dark] [width height] [zoom x y]
//
// With "thumbnail" in place of light or dark, it writes the thumbnail.
#import <Cocoa/Cocoa.h>

#import "PLQDrawing.h"
#import "PLQRenderer.h"

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc < 3) return 64;
        NSString *mode = argc > 3 ? @(argv[3]) : @"light";
        CGSize size = CGSizeMake(argc > 5 ? atof(argv[4]) : 1600, argc > 5 ? atof(argv[5]) : 1200);
        NSError *error = nil;
        NSDate *start = [NSDate date];
        PLQDrawing *drawing = [PLQDrawing drawingWithContentsOfURL:[NSURL fileURLWithPath:@(argv[1])] seconds:30 pieces:4000000 cancelled:nil error:&error];
        if (!drawing) return printf("%s: %s\n", argv[1], error.localizedDescription.UTF8String), 1;
        PLQModelView v = drawing.view;
        printf("%s: %s, %s, %zu lines, %zu triangles, %.2f s %s\n", argv[1], drawing.title.UTF8String,
               drawing.countDescription.UTF8String, v.capsuleCount, v.indexCount / 3, -start.timeIntervalSinceNow, v.note);
        CGImageRef image = nil;
        if ([mode isEqual:@"thumbnail"]) {
            image = [drawing newThumbnailWithWidth:(uint32_t)size.width height:(uint32_t)size.height];
        } else {
            id<MTLDevice> device = MTLCreateSystemDefaultDevice();
            PLQRenderer *renderer = [[PLQRenderer alloc] initWithDrawing:drawing device:device];
            renderer.dark = [mode isEqual:@"dark"];
            PLQCamera *camera = plq_camera_new();
            plq_camera_set_model(camera, drawing.handle);
            plq_camera_set_viewport(camera, size.width / 2, size.height / 2, 0, 0, 0);
            if (argc > 8) plq_camera_zoom(camera, atof(argv[6]), atof(argv[7]), atof(argv[8]));
            PLQCameraState state;
            plq_camera_state(camera, &state);
            image = [renderer newImageWithQueue:[device newCommandQueue] camera:state size:size scale:2];
            plq_camera_free(camera);
        }
        if (!image) return puts("no picture"), 1;
        NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:image];
        [[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:@(argv[2]) atomically:YES];
        CGImageRelease(image);
    }
    return 0;
}
