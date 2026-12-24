#import "PLQDrawing.h"

#import "PLQText.h"

static bool isCancelled(void *context) {
    return ((__bridge BOOL (^)(void))context)();
}

static NSString *number(double value, NSUInteger digits) {
    NSNumberFormatter *format = [[NSNumberFormatter alloc] init];
    format.numberStyle = NSNumberFormatterDecimalStyle;
    format.maximumFractionDigits = digits;
    return [format stringFromNumber:@(value)];
}

@implementation PLQDrawing {
    PLQModel *_model;
}

+ (instancetype)drawingWithContentsOfURL:(NSURL *)url
                                 seconds:(NSTimeInterval)seconds
                                  pieces:(size_t)pieces
                               cancelled:(BOOL (^)(void))cancelled
                                   error:(NSError **)error {
    char message[1024] = "";
    PLQModel *model = nullptr;
    BOOL scoped = [url startAccessingSecurityScopedResource];
    PLQStatus status = plq_model_load(url.fileSystemRepresentation, PLQTurkish(), seconds, pieces, cancelled ? isCancelled : nullptr,
                                      (__bridge void *)cancelled, &model, message, sizeof message);
    if (scoped) [url stopAccessingSecurityScopedResource];
    if (status != PLQLoaded) {
        if (error) {
            NSString *text = @(message) ?: PLQText(@"The file can't be read.", @"Dosya okunamıyor.");
            *error = status == PLQCancelledByCaller
                         ? [NSError errorWithDomain:NSCocoaErrorDomain code:NSUserCancelledError userInfo:nil]
                         : [NSError errorWithDomain:NSCocoaErrorDomain
                                               code:NSFileReadCorruptFileError
                                           userInfo:@{NSLocalizedDescriptionKey : text}];
        }
        return nil;
    }
    PLQDrawing *result = [[self alloc] init];
    result->_model = model;
    plq_model_view(model, &result->_view);
    return result;
}

- (void)dealloc {
    plq_model_free(_model);
}

- (const PLQModel *)handle { return _model; }
- (NSString *)note { return @(_view.note) ?: @""; }

+ (NSString *)describeWidth:(double)width height:(double)height metric:(BOOL)metric {
    NSUInteger digits = fmax(width, height) < 1 ? 3 : 2;
    NSString *mm = [NSString stringWithFormat:@"%@ × %@ mm", number(width, digits), number(height, digits)];
    NSString *inch = [NSString stringWithFormat:@"%@ × %@ in", number(width / 25.4, digits + 1), number(height / 25.4, digits + 1)];
    return [NSString stringWithFormat:@"%@  (%@)", metric ? mm : inch, metric ? inch : mm];
}

- (NSString *)title {
    NSString *kind = @(_view.kind) ?: @"";
    if (_view.kindGuessed) kind = [kind stringByAppendingString:PLQText(@" (by file name)", @" (dosya adına göre)")];
    return [NSString stringWithFormat:@"%@  ·  %@", kind, [PLQDrawing describeWidth:_view.size[0] height:_view.size[1] metric:_view.isMetric]];
}

- (NSArray<NSValue *> *)tools {
    NSMutableArray<NSValue *> *tools = [NSMutableArray array];
    PLQTool tool;
    for (size_t i = 0; plq_model_tool(_model, i, &tool); ++i) [tools addObject:[NSValue valueWithBytes:&tool objCType:@encode(PLQTool)]];
    return tools;
}

- (NSString *)countDescription {
    NSMutableArray<NSString *> *parts = [NSMutableArray array];
    void (^add)(size_t, NSString *, NSString *, NSString *) = ^(size_t n, NSString *one, NSString *many, NSString *turkish) {
        if (n) [parts addObject:[NSString stringWithFormat:@"%@ %@", number(n, 0), PLQText(n == 1 ? one : many, turkish)]];
    };
    if (_view.isDrill) {
        size_t holes = 0, slots = 0;
        PLQTool tool;
        for (size_t i = 0; plq_model_tool(_model, i, &tool); ++i) holes += tool.holes, slots += tool.slots;
        add(holes, @"hole", @"holes", @"delik");
        add(slots, @"slot", @"slots", @"yuva");
        add(_view.toolCount, @"tool", @"tools", @"takım");
    } else {
        add(_view.flashes, @"pad", @"pads", @"ped");
        add(_view.strokes, @"line", @"lines", @"çizgi");
        add(_view.regions, @"area", @"areas", @"alan");
    }
    return [parts componentsJoinedByString:@"  ·  "];
}

- (CGImageRef)newThumbnailWithWidth:(uint32_t)width height:(uint32_t)height {
    NSMutableData *pixels = [NSMutableData dataWithLength:(size_t)width * height * 4];
    if (!plq_model_thumbnail(_model, width, height, (uint8_t *)pixels.mutableBytes, pixels.length)) return nil;
    CGDataProviderRef provider = CGDataProviderCreateWithCFData((__bridge CFDataRef)pixels);
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef image = CGImageCreate(width, height, 8, 32, (size_t)width * 4, space,
                                     (CGBitmapInfo)kCGImageAlphaPremultipliedLast, provider, nullptr, true, kCGRenderingIntentDefault);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    return image;
}

@end
