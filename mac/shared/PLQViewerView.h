#import <Cocoa/Cocoa.h>

NS_ASSUME_NONNULL_BEGIN

// Shows a Gerber or Excellon file, with zoom and move for a mouse and a trackpad.
@interface PLQViewerView : NSView

// Loads in the background and shows a spinner, or a message if it fails.
// `completion` runs on the main thread, and not at all after a newer load.
- (void)loadURL:(NSURL *)url completion:(nullable void (^)(NSError *_Nullable error))completion;
- (void)cancel;
// Loads again what `cancel` stopped. Does nothing if nothing was stopped.
- (void)resume;

// By default, the look follows the appearance of the view.
@property(nonatomic) BOOL dark;

- (IBAction)zoomIn:(nullable id)sender;
- (IBAction)zoomOut:(nullable id)sender;
- (IBAction)zoomToFit:(nullable id)sender;
- (IBAction)switchLook:(nullable id)sender;

// For tests.
@property(nonatomic, readonly) NSView *eventView;
@property(nonatomic, readonly) NSDictionary<NSString *, NSNumber *> *cameraState;
@property(nonatomic, readonly) NSString *pointerText;
- (nullable NSImage *)snapshot;

@end

NS_ASSUME_NONNULL_END
