#import "PLQViewerView.h"

#import <MetalKit/MetalKit.h>
#import <os/log.h>

#import "PLQRenderer.h"
#import "PLQText.h"

#include <atomic>
#include <cmath>
#include <memory>

@class PLQEventView;

@interface PLQViewerView () <MTKViewDelegate>
- (void)moveBy:(NSPoint)delta;
- (void)zoomBy:(double)factor at:(NSPoint)point;
- (void)fit;
// From the center of the view. No point: the pointer is somewhere else.
- (void)pointerIsAt:(nullable NSValue *)point;
@end

// Receives all mouse and trackpad events. Points are from the center, y up.
@interface PLQEventView : NSView
@property(nonatomic, weak) PLQViewerView *viewer;
@end

@implementation PLQEventView {
    NSPoint _last, _start;
    BOOL _moved;
    BOOL _zooms;
    NSTrackingArea *_tracking;
}

// Quick Look moves its window when the background is dragged, and its panel
// isn't always the key window. Both must not get in the way.
- (BOOL)mouseDownCanMoveWindow { return NO; }
- (BOOL)acceptsFirstMouse:(NSEvent *)event { return YES; }
// Space, Escape and the arrow keys belong to Quick Look.
- (BOOL)acceptsFirstResponder { return NO; }

- (NSPoint)pointOf:(NSEvent *)event {
    NSPoint p = [self convertPoint:event.locationInWindow fromView:nil];
    return NSMakePoint(p.x - NSMidX(self.bounds), p.y - NSMidY(self.bounds));
}

- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (_tracking) [self removeTrackingArea:_tracking];
    // The panel of Quick Look is not always the key window.
    _tracking = [[NSTrackingArea alloc] initWithRect:NSZeroRect
                                             options:NSTrackingMouseMoved | NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways | NSTrackingInVisibleRect
                                               owner:self
                                            userInfo:nil];
    [self addTrackingArea:_tracking];
}
- (void)showPointer:(NSEvent *)event { [self.viewer pointerIsAt:[NSValue valueWithPoint:[self pointOf:event]]]; }
- (void)mouseMoved:(NSEvent *)event { [self showPointer:event]; }
- (void)mouseEntered:(NSEvent *)event { [self showPointer:event]; }
- (void)mouseExited:(NSEvent *)event { [self.viewer pointerIsAt:nil]; }

- (void)beginDrag:(NSEvent *)event zooms:(BOOL)zooms {
    _last = _start = [self pointOf:event];
    _moved = NO;
    _zooms = zooms;
}
- (void)continueDrag:(NSEvent *)event {
    NSPoint p = [self pointOf:event];
    NSPoint delta = NSMakePoint(p.x - _last.x, p.y - _last.y);
    if (delta.x == 0 && delta.y == 0) return;
    _last = p;
    _moved = YES;
    if (_zooms) [self.viewer zoomBy:exp(delta.y * 0.01) at:_start];
    else [self.viewer moveBy:delta];
    [self showPointer:event];
}

- (void)mouseDown:(NSEvent *)event { [self beginDrag:event zooms:(event.modifierFlags & NSEventModifierFlagOption) != 0]; }
- (void)mouseDragged:(NSEvent *)event { [self continueDrag:event]; }
- (void)mouseUp:(NSEvent *)event {
    if (event.clickCount == 2 && !_moved) [self.viewer fit];
}
- (void)rightMouseDown:(NSEvent *)event { [self beginDrag:event zooms:NO]; }
- (void)rightMouseDragged:(NSEvent *)event { [self continueDrag:event]; }
- (void)rightMouseUp:(NSEvent *)event {}
- (void)otherMouseDown:(NSEvent *)event { [self beginDrag:event zooms:NO]; }
- (void)otherMouseDragged:(NSEvent *)event { [self continueDrag:event]; }
- (void)otherMouseUp:(NSEvent *)event {}

- (void)scrollWheel:(NSEvent *)event {
    // A trackpad (and a Magic Mouse) reports phases, a wheel doesn't.
    BOOL touch = event.phase != NSEventPhaseNone || event.momentumPhase != NSEventPhaseNone;
    double dx = event.scrollingDeltaX, dy = event.scrollingDeltaY;
    if (touch && !(event.modifierFlags & (NSEventModifierFlagOption | NSEventModifierFlagCommand))) {
        [self.viewer moveBy:NSMakePoint(dx, -dy)];
        [self showPointer:event];
        return;
    }
    double amount = fabs(dy) >= fabs(dx) ? dy : dx;  // Shift swaps the axes
    // Rolling the wheel away enlarges, whatever the scroll direction setting is.
    if (event.isDirectionInvertedFromDevice) amount = -amount;
    double step = event.hasPreciseScrollingDeltas ? 0.01 : 0.12;
    [self.viewer zoomBy:exp(MAX(-0.7, MIN(0.7, amount * step))) at:[self pointOf:event]];
}
- (void)magnifyWithEvent:(NSEvent *)event { [self.viewer zoomBy:MAX(0.2, 1 + event.magnification) at:[self pointOf:event]]; }
- (void)smartMagnifyWithEvent:(NSEvent *)event { [self.viewer fit]; }

- (BOOL)isAccessibilityElement { return YES; }
- (NSAccessibilityRole)accessibilityRole { return NSAccessibilityImageRole; }
- (NSString *)accessibilityLabel { return PLQText(@"Layer of a circuit board", @"Devre kartı katmanı"); }

@end

// Controls that react to the first click, although Quick Look isn't active.
@interface PLQButton : NSButton
@end
@implementation PLQButton
- (BOOL)acceptsFirstMouse:(NSEvent *)event { return YES; }
- (BOOL)acceptsFirstResponder { return NO; }
@end
static const NSUInteger kMaxToolLines = 15;

@implementation PLQViewerView {
    MTKView *_canvas;
    id<MTLCommandQueue> _queue;
    PLQRenderer *_renderer;
    PLQEventView *_eventView;
    NSVisualEffectView *_bar;
    NSTextField *_info, *_counts, *_note, *_message, *_pointer, *_toolList;
    NSValue *_pointerPoint;
    BOOL _lookChosen;
    NSProgressIndicator *_spinner;
    PLQDrawing *_drawing;
    PLQCamera *_camera;
    std::shared_ptr<std::atomic<bool>> _stop;
    // What is loading, or was stopped before it was ready.
    NSURL *_unfinished;
    void (^_completion)(NSError *);
    NSUInteger _toolLines;
}

@synthesize dark = _dark;

- (instancetype)initWithFrame:(NSRect)frame {
    if ((self = [super initWithFrame:frame])) [self setUp];
    return self;
}
- (instancetype)initWithCoder:(NSCoder *)coder {
    if ((self = [super initWithCoder:coder])) [self setUp];
    return self;
}

- (void)setUp {
    _camera = plq_camera_new();
    _toolLines = kMaxToolLines;
    NSAutoresizingMaskOptions fill = NSViewWidthSizable | NSViewHeightSizable;

    id<MTLDevice> device = MTLCreateSystemDefaultDevice();
    _queue = [device newCommandQueue];
    _canvas = [[MTKView alloc] initWithFrame:self.bounds device:device];
    _canvas.autoresizingMask = fill;
    _canvas.colorPixelFormat = PLQColorFormat;
    _canvas.depthStencilPixelFormat = PLQDepthFormat;
    _canvas.sampleCount = PLQSampleCount;
    _canvas.clearDepth = 1;
    // Draws only after a change.
    _canvas.paused = YES;
    _canvas.enableSetNeedsDisplay = YES;
    _canvas.delegate = self;
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    _canvas.colorspace = space;
    CGColorSpaceRelease(space);
    _canvas.hidden = YES;
    [self addSubview:_canvas];

    _eventView = [[PLQEventView alloc] initWithFrame:self.bounds];
    _eventView.autoresizingMask = fill;
    _eventView.viewer = self;

    _message = [NSTextField wrappingLabelWithString:@""];
    _message.alignment = NSTextAlignmentCenter;
    _message.textColor = NSColor.secondaryLabelColor;
    _message.selectable = NO;
    _spinner = [[NSProgressIndicator alloc] initWithFrame:NSZeroRect];
    _spinner.style = NSProgressIndicatorStyleSpinning;
    _spinner.displayedWhenStopped = NO;
    NSTextField * (^label)(void) = ^{
        NSTextField *t = [NSTextField labelWithString:@""];
        t.font = [NSFont monospacedDigitSystemFontOfSize:11 weight:NSFontWeightRegular];
        t.textColor = NSColor.secondaryLabelColor;
        t.lineBreakMode = NSLineBreakByTruncatingTail;
        [t setContentCompressionResistancePriority:NSLayoutPriorityDefaultLow forOrientation:NSLayoutConstraintOrientationHorizontal];
        return t;
    };
    _info = label();
    _info.textColor = NSColor.labelColor;
    _counts = label();
    _note = label();
    _note.textColor = NSColor.systemOrangeColor;
    _note.maximumNumberOfLines = 3;
    _note.lineBreakMode = NSLineBreakByWordWrapping;
    _note.cell.truncatesLastVisibleLine = YES;
    _toolList = label();
    _toolList.maximumNumberOfLines = 0;
    [self setUpBar];

    for (NSView *v in @[ _message, _spinner, _info, _counts, _note, _toolList, _bar ]) {
        v.translatesAutoresizingMaskIntoConstraints = NO;
        [self addSubview:v];
    }
    // Only the bar may take clicks away from the drawing.
    [self addSubview:_eventView positioned:NSWindowBelow relativeTo:_bar];
    [NSLayoutConstraint activateConstraints:@[
        [_message.centerXAnchor constraintEqualToAnchor:self.centerXAnchor],
        [_message.centerYAnchor constraintEqualToAnchor:self.centerYAnchor],
        [_message.widthAnchor constraintLessThanOrEqualToAnchor:self.widthAnchor constant:-40],
        [_spinner.centerXAnchor constraintEqualToAnchor:self.centerXAnchor],
        [_spinner.centerYAnchor constraintEqualToAnchor:self.centerYAnchor],
        [_info.leadingAnchor constraintEqualToAnchor:self.leadingAnchor constant:12],
        [_info.trailingAnchor constraintLessThanOrEqualToAnchor:self.trailingAnchor constant:-12],
        [_info.topAnchor constraintEqualToAnchor:self.topAnchor constant:10],
        [_note.leadingAnchor constraintEqualToAnchor:_info.leadingAnchor],
        [_note.trailingAnchor constraintLessThanOrEqualToAnchor:self.trailingAnchor constant:-12],
        [_counts.leadingAnchor constraintEqualToAnchor:_info.leadingAnchor],
        [_counts.trailingAnchor constraintLessThanOrEqualToAnchor:self.trailingAnchor constant:-12],
        [_counts.topAnchor constraintEqualToAnchor:_info.bottomAnchor constant:3],
        [_note.topAnchor constraintEqualToAnchor:_counts.bottomAnchor constant:3],
        [_toolList.leadingAnchor constraintEqualToAnchor:_info.leadingAnchor],
        [_toolList.topAnchor constraintEqualToAnchor:_note.bottomAnchor constant:6],
        [_bar.centerXAnchor constraintEqualToAnchor:self.centerXAnchor],
        [_bar.bottomAnchor constraintEqualToAnchor:self.bottomAnchor constant:-12],
    ]];
    [self updateLayoutForSize];
}

- (void)setUpBar {
    PLQButton * (^button)(NSString *, NSString *, SEL) = ^(NSString *title, NSString *help, SEL action) {
        PLQButton *b = [PLQButton buttonWithTitle:title target:self action:action];
        b.toolTip = help;
        [b setAccessibilityLabel:help];
        return b;
    };
    _pointer = [NSTextField labelWithString:@""];
    _pointer.font = [NSFont monospacedDigitSystemFontOfSize:11 weight:NSFontWeightRegular];
    _pointer.alignment = NSTextAlignmentRight;
    NSStackView *stack = [NSStackView stackViewWithViews:@[
        button(@"−", PLQText(@"Zoom out", @"Uzaklaştır"), @selector(zoomOut:)),
        button(@"+", PLQText(@"Zoom in", @"Yakınlaştır"), @selector(zoomIn:)),
        button(PLQText(@"Fit", @"Sığdır"), PLQText(@"Show the whole layer", @"Katmanın tamamını göster"), @selector(zoomToFit:)),
        button(@"◐", PLQText(@"Light or dark", @"Açık ya da koyu"), @selector(switchLook:)), _pointer
    ]];
    [_pointer.widthAnchor constraintEqualToConstant:300].active = YES;
    stack.spacing = 6;
    stack.edgeInsets = NSEdgeInsetsMake(6, 8, 6, 8);
    stack.translatesAutoresizingMaskIntoConstraints = NO;
    for (NSControl *c in stack.arrangedSubviews) c.controlSize = NSControlSizeSmall;

    _bar = [[NSVisualEffectView alloc] initWithFrame:NSZeroRect];
    _bar.material = NSVisualEffectMaterialPopover;
    _bar.blendingMode = NSVisualEffectBlendingModeWithinWindow;
    _bar.state = NSVisualEffectStateActive;
    _bar.wantsLayer = YES;
    _bar.layer.cornerRadius = 8;
    _bar.layer.masksToBounds = YES;
    _bar.hidden = YES;
    [_bar addSubview:stack];
    [NSLayoutConstraint activateConstraints:@[
        [stack.leadingAnchor constraintEqualToAnchor:_bar.leadingAnchor], [stack.trailingAnchor constraintEqualToAnchor:_bar.trailingAnchor],
        [stack.topAnchor constraintEqualToAnchor:_bar.topAnchor], [stack.bottomAnchor constraintEqualToAnchor:_bar.bottomAnchor]
    ]];
}

- (void)dealloc {
    if (_stop) *_stop = true;
    plq_camera_free(_camera);
}

#pragma mark Loading

- (void)cancel {
    if (_stop) *_stop = true;
    _stop = nullptr;
    [_spinner stopAnimation:nil];
}

- (void)resume {
    if (_unfinished && !_stop) [self loadURL:_unfinished completion:_completion];
}

- (void)loadURL:(NSURL *)url completion:(void (^)(NSError *))completion {
    [self cancel];
    auto stop = std::make_shared<std::atomic<bool>>(false);
    _stop = stop;
    _unfinished = url;
    _completion = completion;
    _message.stringValue = _info.stringValue = _counts.stringValue = _note.stringValue = _toolList.stringValue = @"";
    _note.toolTip = nil;
    _drawing = nil;  // also keeps the bar away
    _renderer = nil;
    _canvas.hidden = _bar.hidden = YES;
    [_spinner startAnimation:nil];
    id<MTLDevice> device = _canvas.device;
    __weak PLQViewerView *weakSelf = self;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        NSError *error = nil;
        PLQDrawing *drawing = [PLQDrawing drawingWithContentsOfURL:url seconds:30 pieces:4000000 cancelled:^{ return (BOOL)stop->load(); } error:&error];
        PLQRenderer *renderer = drawing && device ? [[PLQRenderer alloc] initWithDrawing:drawing device:device] : nil;
        if (drawing && !renderer)
            error = [NSError errorWithDomain:NSCocoaErrorDomain code:NSFeatureUnsupportedError
                                    userInfo:@{NSLocalizedDescriptionKey : device ? PLQText(@"There is not enough graphics memory for this layer.", @"Bu katman için yeterli grafik belleği yok.")
                                                                                  : PLQText(@"This Mac has no graphics card that supports Metal.", @"Bu Mac'te Metal destekleyen bir ekran kartı yok.")}];
        dispatch_async(dispatch_get_main_queue(), ^{
            PLQViewerView *view = weakSelf;
            if (!view || *stop) return;
            [view->_spinner stopAnimation:nil];
            view->_unfinished = nil;
            view->_completion = nil;
            if (renderer) [view showDrawing:drawing renderer:renderer];
            else view->_message.stringValue = error.localizedDescription;
            if (completion) completion(error);
        });
    });
}

- (void)showDrawing:(PLQDrawing *)drawing renderer:(PLQRenderer *)renderer {
    _drawing = drawing;
    _renderer = renderer;
    _canvas.hidden = _bar.hidden = NO;
    _info.stringValue = drawing.title;
    _counts.stringValue = drawing.countDescription;
    _note.stringValue = drawing.note.length ? [@"⚠︎ " stringByAppendingString:drawing.note] : @"";
    plq_camera_set_model(_camera, drawing.handle);
    if (!_lookChosen) [self followAppearance];
    [self updateLook];
    [self updateLayoutForSize];
#ifdef PLQ_SELF_TEST
    [self performSelector:@selector(testEvents) withObject:nil afterDelay:1];
#elif defined(PLQ_DIAGNOSTICS)
    for (NSNumber *delay in @[ @1, @3, @6 ]) [self performSelector:@selector(writeTimedDiagnostics) withObject:nil afterDelay:delay.doubleValue];
#endif
}

#pragma mark Drawing

- (void)mtkView:(MTKView *)view drawableSizeWillChange:(CGSize)size {}
- (void)drawInMTKView:(MTKView *)view {
    if (!_renderer || view.drawableSize.width < 1 || view.drawableSize.height < 1) return;
        _renderer.dark = _dark;
    view.clearColor = _renderer.background;
    MTLRenderPassDescriptor *pass = view.currentRenderPassDescriptor;
    id<MTLDrawable> drawable = view.currentDrawable;
    if (!pass || !drawable) return;
    PLQCameraState s;
    plq_camera_state(_camera, &s);
    [_renderer drawInPass:pass queue:_queue camera:s size:view.drawableSize scale:view.drawableSize.width / view.bounds.size.width present:drawable];
#ifdef PLQ_DIAGNOSTICS
    os_log(os_log_create("io.github.furkansariboga.PCBLayerQuickLook", "preview"), "Drew %d x %d pixels on the screen layer, occluded %d",
           (int)view.drawableSize.width, (int)view.drawableSize.height, !(self.window.occlusionState & NSWindowOcclusionStateVisible));
#endif
}

#pragma mark Camera

- (void)updateCamera {
    if (!_drawing) return;
    _canvas.needsDisplay = YES;
    [self updatePointer];
#ifdef PLQ_DIAGNOSTICS
    [self recordDiagnostics];
#endif
}

- (void)moveBy:(NSPoint)d {
    plq_camera_pan(_camera, d.x, d.y);
    [self updateCamera];
}
- (void)zoomBy:(double)factor at:(NSPoint)p {
    plq_camera_zoom(_camera, factor, p.x, p.y);
    [self updateCamera];
}
- (void)fit {
    plq_camera_fit(_camera);
    [self updateCamera];
}

- (void)zoomIn:(id)sender { [self zoomBy:1.4 at:NSZeroPoint]; }
- (void)zoomOut:(id)sender { [self zoomBy:1 / 1.4 at:NSZeroPoint]; }
- (void)zoomToFit:(id)sender { [self fit]; }
- (void)switchLook:(id)sender { self.dark = !_dark; }

- (void)pointerIsAt:(NSValue *)point {
    _pointerPoint = point;
    [self updatePointer];
}
// In the coordinates of the file.
- (void)updatePointer {
    if (!_pointerPoint || !_drawing) {
        _pointer.stringValue = @"";
        return;
    }
    PLQCameraState s;
    plq_camera_state(_camera, &s);
    PLQModelView v = _drawing.view;
    double mm[2] = {_pointerPoint.pointValue.x, _pointerPoint.pointValue.y};
    for (int k = 0; k < 2; ++k) mm[k] = mm[k] / s.pointsPerMM + s.target[k] + v.center[k];
    NSString *both[2] = {[NSString localizedStringWithFormat:@"%.3f, %.3f mm", mm[0], mm[1]],
                         [NSString localizedStringWithFormat:@"%.4f, %.4f in", mm[0] / 25.4, mm[1] / 25.4]};
    _pointer.stringValue = [NSString stringWithFormat:@"%@   %@", both[v.isMetric ? 0 : 1], both[v.isMetric ? 1 : 0]];
}

#pragma mark Appearance

- (void)updateLayoutForSize {
    NSSize size = self.bounds.size;
    // In a Finder column there is only room for the drawing.
    BOOL small = size.width < 260 || size.height < 160;
    _bar.hidden = !_drawing || small;
    _pointer.hidden = size.width < 520;
    _info.hidden = _counts.hidden = _note.hidden = small;
    _toolList.hidden = small || size.width < 420 || size.height < 300;
    // Texts and buttons cover nothing when everything is shown.
    [self layoutSubtreeIfNeeded];
    [self fitToolList];
    double left = _toolList.hidden || _toolList.stringValue.length == 0 || size.width < 640 ? 0 : NSMaxX(_toolList.frame);
    double top = _info.hidden || !_drawing ? 0 : size.height - NSMinY(_note.stringValue.length ? _note.frame : _counts.frame);
    plq_camera_set_viewport(_camera, size.width, size.height, left, top, _bar.hidden ? 0 : NSMaxY(_bar.frame));
    [self updateCamera];
}
- (void)setFrameSize:(NSSize)size {
    [super setFrameSize:size];
    if (_camera) [self updateLayoutForSize];
}
- (void)followAppearance {
    _dark = [[self.effectiveAppearance bestMatchFromAppearancesWithNames:@[ NSAppearanceNameAqua, NSAppearanceNameDarkAqua ]]
        isEqual:NSAppearanceNameDarkAqua];
}
- (BOOL)dark { return _dark; }
- (void)setDark:(BOOL)dark {
    _dark = dark;
    _lookChosen = YES;
    [self updateLook];
}
- (void)updateLook {
    // The texts must be readable on the drawing, whatever the window looks like.
    NSAppearance *look = [NSAppearance appearanceNamed:_dark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
    for (NSView *v in @[ _info, _counts, _note, _toolList, _bar ]) v.appearance = _drawing ? look : nil;
    [self updateToolList];
    _canvas.needsDisplay = YES;
}
- (void)viewDidChangeEffectiveAppearance {
    [super viewDidChangeEffectiveAppearance];
    if (_lookChosen) return;
    [self followAppearance];
    [self updateLook];
}
// As many lines as there is room for above the bar.
- (void)fitToolList {
    if (_toolList.hidden || _drawing.tools.count == 0) return;
    double line = _toolList.attributedStringValue.size.height / [_toolList.stringValue componentsSeparatedByString:@"\n"].count;
    double room = NSMaxY(_toolList.frame) - NSMaxY(_bar.frame) - 6;
    NSUInteger lines = MIN(kMaxToolLines, (NSUInteger)MAX(1, floor(room / line)));
    if (lines == _toolLines) return;
    _toolLines = lines;
    [self updateToolList];
    [self layoutSubtreeIfNeeded];
}
// Each tool with its color, size and holes.
- (void)updateToolList {
    NSArray<NSValue *> *tools = _drawing.tools;
    NSMutableAttributedString *text = [[NSMutableAttributedString alloc] init];
    if (tools.count) {
        uint8_t colors[1024];
        plq_model_palette(_drawing.handle, _dark, colors);
        NSFont *font = [NSFont monospacedDigitSystemFontOfSize:11 weight:NSFontWeightRegular];
        NSMutableParagraphStyle *columns = [[NSMutableParagraphStyle alloc] init];
        columns.tabStops = @[
            [[NSTextTab alloc] initWithTextAlignment:NSTextAlignmentLeft location:16 options:@{}],
            [[NSTextTab alloc] initWithTextAlignment:NSTextAlignmentRight location:100 options:@{}],
            [[NSTextTab alloc] initWithTextAlignment:NSTextAlignmentRight location:166 options:@{}],
            [[NSTextTab alloc] initWithTextAlignment:NSTextAlignmentLeft location:180 options:@{}]
        ];
        columns.lineSpacing = 2;
        void (^add)(NSString *, NSColor *) = ^(NSString *s, NSColor *color) {
            [text appendAttributedString:[[NSAttributedString alloc] initWithString:s attributes:@{
                      NSFontAttributeName : font, NSForegroundColorAttributeName : color, NSParagraphStyleAttributeName : columns
                  }]];
        };
        NSUInteger most = _toolLines - 1;
        for (NSUInteger i = 0; i < tools.count; ++i) {
            if (i > 0) add(@"\n", NSColor.secondaryLabelColor);
            if (i == most && tools.count > most + 1) {
                add([NSString stringWithFormat:@"\t+ %lu", (unsigned long)(tools.count - most)], NSColor.secondaryLabelColor);
                break;
            }
            PLQTool tool;
            [tools[i] getValue:&tool];
            const uint8_t *c = colors + tool.color * 4;
            add(@"●", [NSColor colorWithSRGBRed:c[0] / 255.0 green:c[1] / 255.0 blue:c[2] / 255.0 alpha:1]);
            NSString *size = tool.diameter > 0 ? [NSString localizedStringWithFormat:@"%.2f mm\t%.4f in", tool.diameter, tool.diameter / 25.4] : @"?\t";
            NSMutableArray *counts = [NSMutableArray array];
            if (tool.holes) [counts addObject:[NSString stringWithFormat:@"%zu %@", tool.holes, PLQText(tool.holes == 1 ? @"hole" : @"holes", @"delik")]];
            if (tool.slots) [counts addObject:[NSString stringWithFormat:@"%zu %@", tool.slots, PLQText(tool.slots == 1 ? @"slot" : @"slots", @"yuva")]];
            add([NSString stringWithFormat:@"\tT%u\t%@\t%@", tool.number, size, [counts componentsJoinedByString:@", "]], NSColor.secondaryLabelColor);
        }
    }
    _toolList.attributedStringValue = text;
}
- (BOOL)mouseDownCanMoveWindow { return NO; }

#pragma mark Tests

- (NSView *)eventView { return _eventView; }
- (NSDictionary *)cameraState {
    PLQCameraState s;
    plq_camera_state(_camera, &s);
    return @{@"x" : @(s.target[0]), @"y" : @(s.target[1]), @"scale" : @(s.pointsPerMM), @"magnification" : @(s.magnification)};
}
- (NSString *)pointerText { return _pointer.stringValue; }
- (NSImage *)snapshot {
    if (!_renderer) return nil;
    PLQCameraState s;
    plq_camera_state(_camera, &s);
    _renderer.dark = _dark;
    NSSize size = self.bounds.size;
    CGImageRef image = [_renderer newImageWithQueue:_queue camera:s size:NSMakeSize(size.width * 2, size.height * 2) scale:2];
    if (!image) return nil;
    NSImage *result = [[NSImage alloc] initWithCGImage:image size:size];
    CGImageRelease(image);
    return result;
}

#ifdef PLQ_DIAGNOSTICS
// Only in test builds: writes what the extension shows to the system log, which
// tests/verify_quicklook.py reads.
- (void)recordDiagnostics {
    [NSObject cancelPreviousPerformRequestsWithTarget:self selector:@selector(writeDiagnostics) object:nil];
    [self performSelector:@selector(writeDiagnostics) withObject:nil afterDelay:0.15];
}
#ifdef PLQ_SELF_TEST
// Quick Look forwards no synthetic events to an extension, so the test build
// sends them itself, through its real window and the normal search for the view.
- (void)testEvents {
    static os_log_t log = os_log_create("io.github.furkansariboga.PCBLayerQuickLook", "diagnostics");
    NSWindow *window = self.window;
    NSPoint center = [self convertPoint:NSMakePoint(NSMidX(self.bounds), NSMidY(self.bounds)) toView:nil];
    void (^mouse)(NSEventType, int, NSEventModifierFlags) = ^(NSEventType type, int i, NSEventModifierFlags flags) {
        [window sendEvent:[NSEvent mouseEventWithType:type location:NSMakePoint(center.x + i * 12, center.y + i * 5) modifierFlags:flags
                                            timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                                              context:nil eventNumber:i clickCount:1 pressure:1]];
    };
    void (^drag)(NSEventType, NSEventType, NSEventType, NSEventModifierFlags) = ^(NSEventType down, NSEventType move, NSEventType up, NSEventModifierFlags flags) {
        mouse(down, 0, flags);
        for (int i = 1; i <= 8; ++i) mouse(move, i, flags);
        mouse(up, 8, flags);
    };
    void (^scroll)(bool, int, int) = ^(bool trackpad, int dx, int dy) {
        for (int i = 0; i < 4; ++i) {
            CGEventRef e = CGEventCreateScrollWheelEvent(nullptr, trackpad ? kCGScrollEventUnitPixel : kCGScrollEventUnitLine, 2, dy, dx);
            if (trackpad) {
                CGEventSetIntegerValueField(e, kCGScrollWheelEventIsContinuous, 1);
                CGEventSetIntegerValueField(e, kCGScrollWheelEventScrollPhase, i == 0 ? 1 : i == 3 ? 4 : 2);
            }
            [[window.contentView hitTest:[window.contentView.superview convertPoint:center fromView:nil]] scrollWheel:[NSEvent eventWithCGEvent:e]];
            CFRelease(e);
        }
    };
    NSArray *steps = @[
        @[ @"moved by a drag", ^{ drag(NSEventTypeLeftMouseDown, NSEventTypeLeftMouseDragged, NSEventTypeLeftMouseUp, 0); } ],
        @[ @"moved by a right-drag", ^{ drag(NSEventTypeRightMouseDown, NSEventTypeRightMouseDragged, NSEventTypeRightMouseUp, 0); } ],
        @[ @"zoomed by an option-drag", ^{ drag(NSEventTypeLeftMouseDown, NSEventTypeLeftMouseDragged, NSEventTypeLeftMouseUp, NSEventModifierFlagOption); } ],
        @[ @"zoomed by a wheel", ^{ scroll(false, 0, 2); } ],
        @[ @"moved by two fingers", ^{ scroll(true, -15, 10); } ]
    ];
    for (NSUInteger i = 0; i < steps.count; ++i)
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(i * 0.6 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
            os_log(log, "expect %{public}@", steps[i][0]);
            ((void (^)(void))steps[i][1])();
        });
}
#endif
- (void)writeTimedDiagnostics { [self writeDiagnostics]; }
- (void)writeDiagnostics {
    static int count = 0;
    ++count;
    static os_log_t log = os_log_create("io.github.furkansariboga.PCBLayerQuickLook", "diagnostics");
    NSData *state = [NSJSONSerialization dataWithJSONObject:self.cameraState options:0 error:nil];
    os_log(log, "state %d %{public}@", count, [[NSString alloc] initWithData:state encoding:NSUTF8StringEncoding]);
    NSImage *full = [self snapshot];
    NSBitmapImageRep *small = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:nullptr pixelsWide:600 pixelsHigh:450 bitsPerSample:8 samplesPerPixel:4
                                                                        hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithBitmapImageRep:small];
    [full drawInRect:NSMakeRect(0, 0, 600, 450)];
    [NSGraphicsContext restoreGraphicsState];
    NSString *text = [[small representationUsingType:NSBitmapImageFileTypeJPEG properties:@{NSImageCompressionFactor : @0.6}] base64EncodedStringWithOptions:0];
    for (NSUInteger i = 0; i * 800 < text.length; ++i)
        os_log(log, "image %d %lu %{public}@", count, (unsigned long)i, [text substringWithRange:NSMakeRange(i * 800, MIN(800ul, text.length - i * 800))]);
}
#endif

@end
