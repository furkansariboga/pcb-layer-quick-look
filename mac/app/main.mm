// The host app. macOS finds the Quick Look extensions inside of it. It also
// opens Gerber and Excellon files in a window, and shows whether the extensions are active.
#import <Cocoa/Cocoa.h>

#import "PLQText.h"
#import "PLQViewerView.h"

static NSString *const kPreviewExtension = @"io.github.furkansariboga.PCBLayerQuickLook.Preview";

// Runs pluginkit, the only interface to the extension settings.
static NSString *pluginkit(NSArray<NSString *> *arguments) {
    NSTask *task = [[NSTask alloc] init];
    task.executableURL = [NSURL fileURLWithPath:@"/usr/bin/pluginkit"];
    task.arguments = arguments;
    NSPipe *pipe = [NSPipe pipe];
    task.standardOutput = pipe;
    task.standardError = [NSFileHandle fileHandleWithNullDevice];
    if (![task launchAndReturnError:nil]) return @"";
    NSData *data = [pipe.fileHandleForReading readDataToEndOfFile];
    [task waitUntilExit];
    return [[[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding]
        stringByTrimmingCharactersInSet:NSCharacterSet.newlineCharacterSet];
}

@interface AppDelegate : NSObject <NSApplicationDelegate, NSWindowDelegate>
@end

@implementation AppDelegate {
    NSWindow *_welcome;
    NSTextField *_status;
    NSMutableSet<NSWindow *> *_windows;
}

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    if (_windows.count == 0) [self showWelcome:nil];
}
- (BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)visible {
    for (NSWindow *window in app.windows)
        if (window.miniaturized) return YES;  // brings it back
    if (!visible) [self showWelcome:nil];
    return NO;
}
- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)app { return YES; }
- (void)applicationDidBecomeActive:(NSNotification *)notification { [self updateStatus]; }

#pragma mark Files

- (void)application:(NSApplication *)app openURLs:(NSArray<NSURL *> *)urls {
    for (NSURL *url in urls) [self openFile:url];
}

- (void)openFile:(NSURL *)url {
    if (!_windows) _windows = [NSMutableSet set];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 900, 640)
                                                   styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
                                                             NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable
                                                     backing:NSBackingStoreBuffered
                                                       defer:NO];
    window.releasedWhenClosed = NO;
    window.delegate = self;
    window.title = url.lastPathComponent;
    window.representedURL = url;
    window.minSize = NSMakeSize(320, 240);
    PLQViewerView *viewer = [[PLQViewerView alloc] initWithFrame:NSMakeRect(0, 0, 900, 640)];
    window.contentView = viewer;
    [window center];
    [window makeKeyAndOrderFront:nil];
    [_windows addObject:window];
    [viewer loadURL:url completion:nil];
    [NSDocumentController.sharedDocumentController noteNewRecentDocumentURL:url];
}

- (void)windowWillClose:(NSNotification *)notification {
    NSWindow *window = notification.object;
    if ([window.contentView isKindOfClass:PLQViewerView.class]) [(PLQViewerView *)window.contentView cancel];
    [_windows removeObject:window];
}

- (void)openDocument:(id)sender {
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.allowsMultipleSelection = YES;
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"  // the replacement needs macOS 11
    panel.allowedFileTypes = @[
        @"gbr", @"ger", @"gerber", @"art", @"pho", @"gtl", @"gbl", @"gts", @"gbs", @"gto", @"gbo", @"gtp", @"gbp", @"gko", @"gm1", @"gml", @"g1", @"g2", @"g3",
        @"g4", @"drl", @"xln", @"exc", @"ncd"
    ];
#pragma clang diagnostic pop
    if ([panel runModal] == NSModalResponseOK)
        for (NSURL *url in panel.URLs) [self openFile:url];
}

#pragma mark Welcome window

- (void)showWelcome:(id)sender {
    if (!_welcome) [self makeWelcome];
    [self updateStatus];
    [_welcome makeKeyAndOrderFront:nil];
}

- (void)makeWelcome {
    NSTextField * (^text)(NSString *) = ^(NSString *s) {
        NSTextField *t = [NSTextField wrappingLabelWithString:s];
        t.selectable = NO;
        t.preferredMaxLayoutWidth = 440;
        return t;
    };
    NSTextField *title = [NSTextField labelWithString:@"PCB Layer Quick Look"];
    title.font = [NSFont boldSystemFontOfSize:20];
    _status = text(@"");
    NSTextField *help = text(PLQText(@"Select a Gerber or Excellon file in Finder and press Space.\n\n"
                                      "Move: drag, or two fingers on a trackpad\n"
                                      "Zoom: pinch, scroll wheel, or Option-drag\n"
                                      "Show everything: double-click",
                                     @"Finder'da bir Gerber ya da Excellon dosyası seçin ve boşluk tuşuna basın.\n\n"
                                      "Taşıma: sürükleyin ya da trackpad'de iki parmağınızı kaydırın\n"
                                      "Yakınlaştırma: iki parmağınızı açın, fare tekerleğini çevirin ya da Option ile sürükleyin\n"
                                      "Tamamını gösterme: çift tıklayın"));
    NSButton *settings = [NSButton buttonWithTitle:PLQText(@"Extension Settings…", @"Eklenti Ayarları…") target:self action:@selector(openSettings:)];
    NSButton *open = [NSButton buttonWithTitle:PLQText(@"Open File…", @"Dosya Aç…") target:self action:@selector(openDocument:)];
    open.keyEquivalent = @"\r";
    NSStackView *buttons = [NSStackView stackViewWithViews:@[ settings, open ]];

    NSStackView *stack = [NSStackView stackViewWithViews:@[ title, _status, help, buttons ]];
    stack.orientation = NSUserInterfaceLayoutOrientationVertical;
    stack.alignment = NSLayoutAttributeLeading;
    stack.spacing = 14;
    stack.edgeInsets = NSEdgeInsetsMake(20, 24, 20, 24);
    // The edge inset on the right does not hold for views that are aligned to the left.
    for (NSView *view in stack.arrangedSubviews) [stack.trailingAnchor constraintGreaterThanOrEqualToAnchor:view.trailingAnchor constant:24].active = YES;
    _welcome = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 488, 360)
                                           styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable
                                             backing:NSBackingStoreBuffered
                                               defer:NO];
    _welcome.releasedWhenClosed = NO;
    _welcome.title = @"PCB Layer Quick Look";
    _welcome.contentView = stack;
    [_welcome setContentSize:stack.fittingSize];
    [_welcome center];
}

- (void)updateStatus {
    if (!_welcome) return;
    // The first character says what the user chose: + on, - off.
    NSString *own = pluginkit(@[ @"-m", @"-i", kPreviewExtension ]);
    if (own.length == 0) _status.stringValue = PLQText(@"⚠️ macOS has not found the extension yet. Move this app to the Applications folder and open it again.",
                                                               @"⚠️ macOS eklentiyi henüz bulmadı. Uygulamayı Uygulamalar klasörüne taşıyıp yeniden açın.");
    else if ([own hasPrefix:@"-"]) _status.stringValue = PLQText(@"⚠️ The extension is turned off. Turn it on in the extension settings, under Quick Look.",
                                                                         @"⚠️ Eklenti kapalı. Eklenti ayarlarında, Quick Look (Göz At) bölümünden açın.");
    else _status.stringValue = PLQText(@"✅ The Quick Look extension is active.", @"✅ Quick Look eklentisi etkin.");
}

// The name and the year come from NSHumanReadableCopyright in Info.plist.
- (void)showAbout:(id)sender {
    NSMutableParagraphStyle *centered = [[NSMutableParagraphStyle alloc] init];
    centered.alignment = NSTextAlignmentCenter;
    NSDictionary *style = @{
        NSFontAttributeName : [NSFont systemFontOfSize:NSFont.smallSystemFontSize],
        NSForegroundColorAttributeName : NSColor.secondaryLabelColor,
        NSParagraphStyleAttributeName : centered
    };
    NSMutableAttributedString *credits = [[NSMutableAttributedString alloc] init];
    void (^add)(NSString *, NSURL *) = ^(NSString *text, NSURL *link) {
        NSMutableDictionary *attributes = [style mutableCopy];
        if (link) attributes[NSLinkAttributeName] = link;
        [credits appendAttributedString:[[NSAttributedString alloc] initWithString:text attributes:attributes]];
    };
    NSURL *licenses = [NSBundle.mainBundle.resourceURL URLByAppendingPathComponent:@"Licenses"];
    add(PLQText(@"Free and open source, under the ", @"Ücretsiz ve açık kaynak: "), nil);
    add(PLQText(@"MIT License", @"MIT Lisansı"), [licenses URLByAppendingPathComponent:@"LICENSE.txt"]);
    add(@"\n", nil);
    add(PLQText(@"Licenses of the software in this app", @"Uygulamadaki yazılımların lisansları"), [licenses URLByAppendingPathComponent:@"NOTICES.txt"]);
    add(@"\n", nil);
    add(@"github.com/furkansariboga/pcb-layer-quick-look", [NSURL URLWithString:@"https://github.com/furkansariboga/pcb-layer-quick-look"]);
    [NSApp activateIgnoringOtherApps:YES];
    [NSApp orderFrontStandardAboutPanelWithOptions:@{NSAboutPanelOptionCredits : credits, NSAboutPanelOptionVersion : @""}];
}

- (void)openSettings:(id)sender {
    NSString *address = @"x-apple.systempreferences:com.apple.ExtensionsPreferences";
    if (@available(macOS 13, *)) address = @"x-apple.systempreferences:com.apple.LoginItems-Settings.extension";
    [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:address]];
}

@end

static NSMenu *makeMenu(void) {
    NSMenu *bar = [[NSMenu alloc] init];
    NSMenu * (^add)(NSString *) = ^(NSString *title) {
        NSMenuItem *item = [bar addItemWithTitle:title action:nil keyEquivalent:@""];
        item.submenu = [[NSMenu alloc] initWithTitle:title];
        return item.submenu;
    };
    NSMenu *app = add(@"PCB Layer Quick Look");
    [app addItemWithTitle:PLQText(@"About PCB Layer Quick Look", @"PCB Layer Quick Look Hakkında") action:@selector(showAbout:) keyEquivalent:@""];
    [app addItemWithTitle:PLQText(@"Quick Look Setup…", @"Quick Look Kurulumu…") action:@selector(showWelcome:) keyEquivalent:@","];
    [app addItem:NSMenuItem.separatorItem];
    [app addItemWithTitle:PLQText(@"Hide PCB Layer Quick Look", @"PCB Layer Quick Look’u Gizle") action:@selector(hide:) keyEquivalent:@"h"];
    [app addItemWithTitle:PLQText(@"Quit PCB Layer Quick Look", @"PCB Layer Quick Look’tan Çık") action:@selector(terminate:) keyEquivalent:@"q"];
    NSMenu *file = add(PLQText(@"File", @"Dosya"));
    [file addItemWithTitle:PLQText(@"Open…", @"Aç…") action:@selector(openDocument:) keyEquivalent:@"o"];
    [file addItemWithTitle:PLQText(@"Close", @"Kapat") action:@selector(performClose:) keyEquivalent:@"w"];
    // The view in the window answers to these.
    NSMenu *view = add(PLQText(@"View", @"Görüntü"));
    [view addItemWithTitle:PLQText(@"Zoom In", @"Yakınlaştır") action:@selector(zoomIn:) keyEquivalent:@"+"];
    [view addItemWithTitle:PLQText(@"Zoom Out", @"Uzaklaştır") action:@selector(zoomOut:) keyEquivalent:@"-"];
    [view addItemWithTitle:PLQText(@"Show Everything", @"Tamamını Göster") action:@selector(zoomToFit:) keyEquivalent:@"0"];
    [view addItemWithTitle:PLQText(@"Light or Dark", @"Açık ya da Koyu") action:@selector(switchLook:) keyEquivalent:@"d"];
    NSMenu *window = add(PLQText(@"Window", @"Pencere"));
    [window addItemWithTitle:PLQText(@"Minimize", @"Küçült") action:@selector(performMiniaturize:) keyEquivalent:@"m"];
    [window addItemWithTitle:PLQText(@"Zoom", @"Büyüt") action:@selector(performZoom:) keyEquivalent:@""];
    NSApp.windowsMenu = window;
    return bar;
}

int main() {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        AppDelegate *delegate = [[AppDelegate alloc] init];
        app.delegate = delegate;
        app.mainMenu = makeMenu();
        [app run];
    }
    return 0;
}
