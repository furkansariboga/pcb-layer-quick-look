// Sends real event objects to the viewer and checks what it does, without
// showing a window: viewer-test <samples>
#import <Cocoa/Cocoa.h>
#import <Quartz/Quartz.h>

#import "PLQDrawing.h"
#import "PLQViewerView.h"

static int failures = 0;
#define CHECK(condition)                                                                       \
    do {                                                                                       \
        if (!(condition)) ++failures, printf("line %d: failed: %s\n", __LINE__, #condition); \
    } while (0)

// AppKit has no public way to make these events.
@interface GestureEvent : NSEvent
@property(nonatomic) NSPoint point;
@property(nonatomic) CGFloat amount;
@end
@implementation GestureEvent
- (NSPoint)locationInWindow { return self.point; }
- (CGFloat)magnification { return self.amount; }
@end

static NSWindow *window;
static PLQViewerView *viewer;

static NSEvent *mouseEvent(NSEventType type, CGFloat x, CGFloat y, NSEventModifierFlags flags, NSInteger clicks) {
    return [NSEvent mouseEventWithType:type location:NSMakePoint(x, y) modifierFlags:flags timestamp:0 windowNumber:window.windowNumber
                               context:nil eventNumber:0 clickCount:clicks pressure:1];
}
static void mouse(NSEventType type, CGFloat x, CGFloat y, NSEventModifierFlags flags, NSInteger clicks) {
    NSEvent *e = mouseEvent(type, x, y, flags, clicks);
    NSView *v = [viewer hitTest:NSMakePoint(x, y)];
    CHECK(v == viewer.eventView);
    switch (type) {
        case NSEventTypeLeftMouseDown: [v mouseDown:e]; break;
        case NSEventTypeLeftMouseDragged: [v mouseDragged:e]; break;
        case NSEventTypeLeftMouseUp: [v mouseUp:e]; break;
        case NSEventTypeRightMouseDown: [v rightMouseDown:e]; break;
        case NSEventTypeRightMouseDragged: [v rightMouseDragged:e]; break;
        case NSEventTypeMouseMoved: [v mouseMoved:e]; break;
        default: abort();
    }
}
static void drag(CGFloat dx, CGFloat dy, NSEventModifierFlags flags) {
    mouse(NSEventTypeLeftMouseDown, 300, 200, flags, 1);
    for (int i = 1; i <= 5; ++i) mouse(NSEventTypeLeftMouseDragged, 300 + dx * i / 5, 200 + dy * i / 5, flags, 1);
    mouse(NSEventTypeLeftMouseUp, 300 + dx, 200 + dy, flags, 1);
}
static void scroll(int dx, int dy, bool trackpad, CGEventFlags flags) {
    CGEventRef e = CGEventCreateScrollWheelEvent(nullptr, trackpad ? kCGScrollEventUnitPixel : kCGScrollEventUnitLine, 2, dy, dx);
    if (trackpad) {
        CGEventSetIntegerValueField(e, kCGScrollWheelEventIsContinuous, 1);
        CGEventSetIntegerValueField(e, kCGScrollWheelEventScrollPhase, 2);  // changed
    }
    CGEventSetFlags(e, flags);
    [viewer.eventView scrollWheel:[NSEvent eventWithCGEvent:e]];
    CFRelease(e);
}
static double value(NSString *key) { return viewer.cameraState[key].doubleValue; }
static bool moved(NSDictionary *a) { return hypot([a[@"x"] doubleValue] - value(@"x"), [a[@"y"] doubleValue] - value(@"y")) > 0.01; }
static double zoomed(NSDictionary *a) { return value(@"scale") / [a[@"scale"] doubleValue]; }
static bool fitted(void) { return fabs(value(@"magnification") - 1) < 1e-9; }

static NSError *load(NSString *path) {
    __block NSError *result = nil;
    __block BOOL done = NO;
    [viewer loadURL:[NSURL fileURLWithPath:path] completion:^(NSError *error) { result = error; done = YES; }];
    NSDate *limit = [NSDate dateWithTimeIntervalSinceNow:60];
    while (!done && limit.timeIntervalSinceNow > 0) [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.02]];
    CHECK(done);
    return result;
}

static NSBitmapImageRep *picture(NSString *saveTo) {
    NSBitmapImageRep *rep = [NSBitmapImageRep imageRepWithData:[viewer snapshot].TIFFRepresentation];
    if (saveTo) [[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:saveTo atomically:YES];
    return rep;
}
// The view with its texts and controls, which a picture of the layer doesn't have.
static void wholeView(NSString *saveTo) {
    [viewer layoutSubtreeIfNeeded];
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.1]];
    NSSize size = viewer.bounds.size;
    NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:nullptr pixelsWide:(NSInteger)size.width * 2 pixelsHigh:(NSInteger)size.height * 2
                                                                 bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace
                                                                   bytesPerRow:0 bitsPerPixel:0];
    rep.size = size;
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithBitmapImageRep:rep];
    [[viewer snapshot] drawInRect:viewer.bounds];
    for (NSView *v in viewer.subviews) {
        if (v.hidden || v == viewer.eventView || [v isKindOfClass:NSClassFromString(@"MTKView")] || v.bounds.size.width < 1) continue;
        if ([v isKindOfClass:NSVisualEffectView.class]) {
            [[NSColor colorWithWhite:viewer.dark ? 0.25 : 0.94 alpha:1] set];
            [[NSBezierPath bezierPathWithRoundedRect:v.frame xRadius:8 yRadius:8] fill];
        }
        NSRect bounds = v.bounds;
        NSBitmapImageRep *part = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:nullptr pixelsWide:(NSInteger)ceil(bounds.size.width * 2)
                                                                         pixelsHigh:(NSInteger)ceil(bounds.size.height * 2) bitsPerSample:8 samplesPerPixel:4
                                                                           hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
        part.size = bounds.size;
        [v cacheDisplayInRect:bounds toBitmapImageRep:part];
        [part drawInRect:v.frame fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1 respectFlipped:YES hints:nil];
    }
    [NSGraphicsContext restoreGraphicsState];
    [[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:saveTo atomically:YES];
}
static bool isBackground(NSBitmapImageRep *r, NSInteger x, NSInteger y) {
    NSColor *a = [r colorAtX:1 y:1], *b = [r colorAtX:x y:y];
    return fabs(a.redComponent - b.redComponent) + fabs(a.greenComponent - b.greenComponent) + fabs(a.blueComponent - b.blueComponent) < 0.05;
}
// How much of the picture differs from the background.
static double coverage(NSBitmapImageRep *r) {
    int hits = 0, total = 0;
    for (NSInteger y = 0; y < r.pixelsHigh; y += 5)
        for (NSInteger x = 0; x < r.pixelsWide; x += 5, ++total) hits += !isBackground(r, x, y);
    return total ? (double)hits / total : 0;
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc < 2) return 64;
        NSString *samples = @(argv[1]);
        NSString * (^sample)(NSString *) = ^(NSString *name) { return [samples stringByAppendingPathComponent:name]; };
        [NSApplication sharedApplication];
        NSApp.activationPolicy = NSApplicationActivationPolicyProhibited;
        window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 600, 400) styleMask:NSWindowStyleMaskTitled
                                               backing:NSBackingStoreBuffered defer:NO];
        viewer = [[PLQViewerView alloc] initWithFrame:NSMakeRect(0, 0, 600, 400)];
        window.contentView = viewer;

        // The picture of the graphics card agrees with the one of the core, which is
        // tested on its own.
        for (NSString *name in @[ @"board-F_Cu.gbr", @"board-B_Cu.gbr", @"board-In1_Cu.g2", @"board-F_Mask.gts", @"board-F_Silkscreen.gto", @"board-Edge_Cuts.gm1",
                                  @"board-PTH.drl", @"board-NPTH.drl", @"mix.gbr" ]) {
            CHECK(load(sample(name)) == nil);
            viewer.dark = NO;
            NSBitmapImageRep *shown = picture(sample([name stringByAppendingString:@".view.png"]));
            PLQDrawing *drawing = [PLQDrawing drawingWithContentsOfURL:[NSURL fileURLWithPath:sample(name)] seconds:30 pieces:4000000 cancelled:nil error:nil];
            CGImageRef image = [drawing newThumbnailWithWidth:1200 height:800];
            NSBitmapImageRep *core = [[NSBitmapImageRep alloc] initWithCGImage:image];
            CGImageRelease(image);
            // They have different margins: compare places on the board.
            double a = value(@"scale") * 2, b = fmin(1200 * 0.88 / drawing.view.size[0], 800 * 0.88 / drawing.view.size[1]);
            int different = 0, total = 0;
            for (double x = -drawing.view.size[0] / 2; x < drawing.view.size[0] / 2; x += 0.27)
                for (double y = -drawing.view.size[1] / 2; y < drawing.view.size[1] / 2; y += 0.27, ++total)
                    different += isBackground(shown, (NSInteger)(600 + (x - value(@"x")) * a), (NSInteger)(400 - (y - value(@"y")) * a)) !=
                                 isBackground(core, (NSInteger)(600 + x * b), (NSInteger)(400 - y * b));
            printf("%s covers %.1f%% of the view, %.2f%% different\n", name.UTF8String, coverage(shown) * 100, 100.0 * different / total);
            CHECK(coverage(shown) > 0.001 && different < total * 0.04);
        }

        CHECK(load(sample(@"board-F_Cu.gbr")) == nil);
        CHECK(fitted());
        NSDictionary *s = viewer.cameraState;
        // Nothing moves until the user does something.
        NSBitmapImageRep *before = picture(nil);
        [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:1]];
        CHECK([viewer.cameraState isEqual:s] && [before.TIFFRepresentation isEqual:picture(nil).TIFFRepresentation]);

        drag(80, 30, 0);
        CHECK(moved(s) && zoomed(s) == 1);
        CHECK(fabs(([s[@"x"] doubleValue] - value(@"x")) * value(@"scale") - 80) < 1e-6);
        s = viewer.cameraState, drag(0, 40, NSEventModifierFlagOption);
        CHECK(zoomed(s) > 1.1);
        s = viewer.cameraState;
        mouse(NSEventTypeRightMouseDown, 200, 200, 0, 1), mouse(NSEventTypeRightMouseDragged, 240, 230, 0, 1);
        CHECK(moved(s) && zoomed(s) == 1);
        mouse(NSEventTypeLeftMouseDown, 300, 200, 0, 2), mouse(NSEventTypeLeftMouseUp, 300, 200, 0, 2);
        CHECK(fitted());

        s = viewer.cameraState, scroll(0, 3, false, 0);  // a wheel, rolled away
        CHECK(zoomed(s) > 1.1);
        s = viewer.cameraState, scroll(0, -3, false, 0);
        CHECK(zoomed(s) < 0.9);
        s = viewer.cameraState, scroll(25, 10, true, 0);  // two fingers
        CHECK(moved(s) && zoomed(s) == 1);
        s = viewer.cameraState, scroll(0, 10, true, kCGEventFlagMaskAlternate);
        CHECK(zoomed(s) != 1);

        // The coordinates under the pointer, which stay the same while it zooms.
        [viewer zoomToFit:nil];
        mouse(NSEventTypeMouseMoved, 300 - value(@"x") * value(@"scale"), 200 - value(@"y") * value(@"scale"), 0, 0);
        NSString *center = viewer.pointerText;
        printf("in the center: %s\n", center.UTF8String);
        CHECK([center containsString:@"31"] && [center containsString:@"20"] && [center containsString:@"mm"] && [center containsString:@"in"]);
        mouse(NSEventTypeMouseMoved, 350, 220, 0, 0);
        NSString *there = viewer.pointerText;
        CHECK(![there isEqual:center]);
        GestureEvent *g = [[GestureEvent alloc] init];
        g.point = NSMakePoint(350, 220);
        g.amount = 0.3;
        s = viewer.cameraState, [viewer.eventView magnifyWithEvent:g];
        CHECK(fabs(zoomed(s) - 1.3) < 1e-6 && [viewer.pointerText isEqual:there]);
        [viewer.eventView mouseExited:mouseEvent(NSEventTypeMouseMoved, 0, 0, 0, 0)];
        CHECK(viewer.pointerText.length == 0);
        [viewer.eventView smartMagnifyWithEvent:g];
        CHECK(fitted());
        s = viewer.cameraState, [viewer zoomIn:nil];
        CHECK(zoomed(s) > 1.2);
        [viewer zoomOut:nil];
        CHECK(fabs(zoomed(s) - 1) < 1e-9);

        // Round from near, too: the edge of a hole of 0.3 mm, about 100 times enlarged
        CHECK(load(sample(@"board-PTH.drl")) == nil);
        double hole[2] = {12.5 - 31, 36 - 19.5};  // from the center of the layer
        double place[2] = {300 + (hole[0] - value(@"x")) * value(@"scale"), 200 + (hole[1] - value(@"y")) * value(@"scale")};
        g.point = NSMakePoint(place[0], place[1]);
        for (int i = 0; i < 2; ++i) g.amount = 9, [viewer.eventView magnifyWithEvent:g];
        drag(300 - place[0], 200 - place[1], 0);
        NSBitmapImageRep *near = picture(sample(@"view-enlarged.png"));
        double radius = 0.15 * value(@"scale") * 2;
        printf("a hole with a radius of %.1f pixels\n", radius);
        CHECK(radius > 100);
        for (int i = 0; i < 360; i += 7) {
            double c = cos(i * M_PI / 180), d = sin(i * M_PI / 180);
            CHECK(!isBackground(near, (NSInteger)(600 + c * (radius - 2)), (NSInteger)(400 + d * (radius - 2))));
            CHECK(isBackground(near, (NSInteger)(600 + c * (radius + 2)), (NSInteger)(400 + d * (radius + 2))));
        }

        [viewer setFrameSize:NSMakeSize(900, 640)];
        for (NSString *name in @[ @"board-F_Cu.gbr", @"board-PTH.drl", @"old.drl" ])
            for (NSNumber *dark in @[ @NO, @YES ]) {
                CHECK(load(sample(name)) == nil);
                viewer.dark = dark.boolValue;
                [viewer.eventView mouseMoved:mouseEvent(NSEventTypeMouseMoved, 500, 300, 0, 0)];
                wholeView(sample([NSString stringWithFormat:@"whole-%@-%@.png", name, dark]));
            }
        [viewer setFrameSize:NSMakeSize(600, 400)];
        for (NSString *name in @[ @"map.gml", @"letter.gbr", @"missing.gbr" ]) {
            NSError *error = load(sample(name));
            CHECK(error != nil);
            printf("%s: %s\n", name.UTF8String, error.localizedDescription.UTF8String);
        }
        [viewer setFrameSize:NSMakeSize(610, 410)];
        for (NSView *v in viewer.subviews)
            if ([v isKindOfClass:NSVisualEffectView.class]) CHECK(v.hidden);  // no tools on top of the message

        // The list of tools never reaches the bar, and shows what there is room for.
        NSMutableString *many = [NSMutableString stringWithString:@"M48\nMETRIC\n"];
        for (int i = 1; i <= 30; ++i) [many appendFormat:@"T%dC%d.%d\n", i, i / 10, i % 10];
        [many appendString:@"%\n"];
        for (int i = 1; i <= 30; ++i) [many appendFormat:@"T%d\nX%d.0Y%d.0\n", i, i * 3, i % 7 * 5];
        [many appendString:@"M30\n"];
        CHECK([many writeToFile:sample(@"many.drl") atomically:YES encoding:NSUTF8StringEncoding error:nil]);
        [viewer setFrameSize:NSMakeSize(700, 640)];
        CHECK(load(sample(@"many.drl")) == nil);
        NSTextField *list = [viewer valueForKey:@"_toolList"];
        NSView *bar = [viewer valueForKey:@"_bar"];
        for (NSNumber *height in @[ @640, @420, @360, @320, @300, @260, @640 ]) {
            [viewer setFrameSize:NSMakeSize(700, height.doubleValue)];
            [viewer layoutSubtreeIfNeeded];
            NSUInteger lines = [list.stringValue componentsSeparatedByString:@"\n"].count;
            printf("%d high: %lu lines, %.0f above the bar%s\n", height.intValue, (unsigned long)lines, NSMinY(list.frame) - NSMaxY(bar.frame), list.hidden ? ", hidden" : "");
            CHECK(list.hidden || NSMinY(list.frame) >= NSMaxY(bar.frame));
            CHECK(height.intValue < 300 || !list.hidden);
            CHECK(height.intValue != 640 || lines == 15);
            wholeView(sample([NSString stringWithFormat:@"whole-many-%@.png", height]));
        }

        // A preview that disappears while it loads is loaded when it comes back.
        NSViewController<QLPreviewingController> *preview = [[NSClassFromString(@"PreviewViewController") alloc] init];
        PLQViewerView *shown = (PLQViewerView *)preview.view;
        void (^wait)(double) = ^(double seconds) { [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:seconds]]; };
        __block int answers = 0;
        [preview viewWillAppear];
        [preview preparePreviewOfFileAtURL:[NSURL fileURLWithPath:sample(@"board-F_Cu.gbr")] completionHandler:^(NSError *error) { ++answers; }];
        [preview viewDidDisappear];
        wait(1);
        CHECK(answers == 1 && [shown snapshot] == nil);
        [preview viewWillAppear];
        wait(2);
        CHECK(answers == 1 && [shown snapshot] != nil);
        // What is already shown stays as it is.
        [shown zoomIn:nil];
        NSDictionary *zoomedIn = shown.cameraState;
        [preview viewDidDisappear];
        [preview viewWillAppear];
        wait(0.5);
        CHECK([shown snapshot] != nil && [shown.cameraState isEqual:zoomedIn]);

        // Quick Look keeps the keyboard, and dragging doesn't move the window.
        CHECK(!viewer.eventView.acceptsFirstResponder && !viewer.eventView.mouseDownCanMoveWindow);
        CHECK([viewer.eventView acceptsFirstMouse:nil]);
        [viewer setFrameSize:NSMakeSize(200, 120)];  // a Finder column
        CHECK(load(sample(@"board-F_Cu.gbr")) == nil && fitted());
    }
    printf(failures ? "%d checks failed\n" : "all checks passed\n", failures);
    return failures != 0;
}
