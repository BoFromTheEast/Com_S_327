#import <AppKit/AppKit.h>
#import <unistd.h>

@interface BattleView : NSView
@property(nonatomic, strong) NSData *pixels;
@property(nonatomic, strong) NSMutableArray<NSString *> *keys;
@property(nonatomic) size_t width;
@property(nonatomic) size_t height;
@end

@implementation BattleView
- (BOOL)acceptsFirstResponder { return YES; }

- (void)keyDown:(NSEvent *)event {
    if (event.isARepeat) return;
    NSString *key = nil;
    switch (event.keyCode) {
        case 123: key = @"left"; break;
        case 124: key = @"right"; break;
        case 125: key = @"down"; break;
        case 126: key = @"up"; break;
        case 36: case 49: case 76: key = @"confirm"; break;
        case 53: key = @"back"; break;
        default: {
            NSString *input = event.charactersIgnoringModifiers.lowercaseString;
            if (input.length != 1) return;
            unichar character = [input characterAtIndex:0];
            if ((character >= '1' && character <= '9') || [@"prsbf" containsString:input]) {
                key = input;
            } else if (character == 'q') {
                key = @"quit";
            }
        }
    }
    if (key) [self.keys addObject:key];
}

- (void)drawRect:(NSRect)dirty {
    [[NSColor blackColor] setFill];
    NSRectFill(dirty);
    if (!self.pixels) return;
    CGContextRef context = NSGraphicsContext.currentContext.CGContext;
    CGDataProviderRef provider = CGDataProviderCreateWithCFData((__bridge CFDataRef)self.pixels);
    CGColorSpaceRef colorSpace = CGColorSpaceCreateDeviceRGB();
    CGImageRef frame = CGImageCreate(
        self.width, self.height, 8, 32, self.width * 4, colorSpace,
        kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst,
        provider, NULL, false, kCGRenderingIntentDefault
    );
    CGContextSetInterpolationQuality(context, kCGInterpolationNone);
    CGContextDrawImage(context, self.bounds, frame);
    CGImageRelease(frame);
    CGColorSpaceRelease(colorSpace);
    CGDataProviderRelease(provider);
}
@end

@interface BattleWindowDelegate : NSObject <NSWindowDelegate>
@property(nonatomic, strong) BattleView *view;
@end

@implementation BattleWindowDelegate
- (void)windowWillClose:(NSNotification *)notification {
    [self.view.keys addObject:@"closed"];
}
@end

int main(int argc, const char **argv) {
    @autoreleasepool {
        if (argc != 3) return 1;
        size_t width = (size_t)strtoul(argv[1], NULL, 10);
        size_t height = (size_t)strtoul(argv[2], NULL, 10);
        if (!width || !height || width > 2048 || height > 2048) return 1;
        NSApplication *app = [NSApplication sharedApplication];
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        [app finishLaunching];
        BattleView *view = [[BattleView alloc] initWithFrame:NSMakeRect(0, 0, width * 2, height * 2)];
        view.width = width;
        view.height = height;
        view.keys = [NSMutableArray array];
        BattleWindowDelegate *delegate = [BattleWindowDelegate new];
        delegate.view = view;
        NSWindow *window = [[NSWindow alloc] initWithContentRect:view.frame
            styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable
            backing:NSBackingStoreBuffered defer:NO];
        window.releasedWhenClosed = NO;
        window.title = @"COM S 327 — Battle";
        window.contentView = view;
        window.delegate = delegate;
        [window center];
        [window makeFirstResponder:view];
        [window makeKeyAndOrderFront:nil];
        [app activateIgnoringOtherApps:YES];

        puts("ready");
        fflush(stdout);
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INTERACTIVE, 0), ^{
            size_t count = width * height * 4;
            while (true) {
                @autoreleasepool {
                    NSMutableData *frame = [NSMutableData dataWithLength:count];
                    if (fread(frame.mutableBytes, 1, count, stdin) != count) break;
                    dispatch_sync(dispatch_get_main_queue(), ^{
                        view.pixels = frame;
                        [view setNeedsDisplay:YES];
                        puts([[view.keys componentsJoinedByString:@" "] UTF8String]);
                        fflush(stdout);
                        [view.keys removeAllObjects];
                    });
                }
            }
            dispatch_async(dispatch_get_main_queue(), ^{ [app terminate:nil]; });
        });
        [app run];
    }
    return 0;
}
