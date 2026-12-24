#import <Foundation/Foundation.h>

// The interface is in English and Turkish. The languages of the user decide, not
// those of the app, because a preview runs inside of a bundle of its own.
static inline BOOL PLQTurkish(void) {
    for (NSString *language in NSLocale.preferredLanguages) {
        if ([language hasPrefix:@"tr"]) return YES;
        if ([language hasPrefix:@"en"]) return NO;
    }
    return NO;
}
static inline NSString *PLQText(NSString *english, NSString *turkish) { return PLQTurkish() ? turkish : english; }
