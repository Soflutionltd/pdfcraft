// Finder sends 'pdoc' before AppKit finishes launching, or to the running app.
// Keep this bridge inside the desktop binary. The Rust event adapter still owns
// 'odoc' and 'quit', and winit remains the application delegate.
#import <AppKit/AppKit.h>
#import <PDFKit/PDFKit.h>

@interface PdfCraftFinderPrint : NSObject
@end

@implementation PdfCraftFinderPrint

static BOOL launching;
static BOOL presenting;

+ (void)load {
    @autoreleasepool {
        NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
        [center addObserver:self selector:@selector(install:) name:NSApplicationWillFinishLaunchingNotification object:nil];
        [center addObserver:self selector:@selector(ready:) name:NSApplicationDidFinishLaunchingNotification object:nil];
    }
}

+ (void)install:(NSNotification *)notification {
    launching = YES;
    [NSAppleEventManager.sharedAppleEventManager setEventHandler:self
                                                    andSelector:@selector(printDocuments:reply:)
                                                  forEventClass:kCoreEventClass
                                                     andEventID:kAEPrintDocuments];
}

+ (void)ready:(NSNotification *)notification {
    launching = NO;
}

+ (NSError *)failure:(NSInteger)code url:(NSURL *)url {
    return [NSError errorWithDomain:NSCocoaErrorDomain code:code userInfo:url ? @{ NSURLErrorKey: url } : nil];
}

+ (BOOL)isPrintableFile:(NSURL *)url error:(NSError **)error {
    if (!url.isFileURL || (url.host.length && ![url.host isEqualToString:@"localhost"])) {
        if (error) *error = [self failure:NSFileReadUnsupportedSchemeError url:nil];
        return NO;
    }
    NSNumber *regular = nil;
    if (![url getResourceValue:&regular forKey:NSURLIsRegularFileKey error:error]) return NO;
    if (!regular.boolValue) {
        if (error) *error = [self failure:NSFileReadUnsupportedSchemeError url:url];
        return NO;
    }

    return YES;
}

+ (NSPrintOperation *)operationForURL:(NSURL *)url error:(NSError **)error {
    if (![self isPrintableFile:url error:error]) return nil;
    PDFDocument *document = [[PDFDocument alloc] initWithURL:url];
    if (!document) {
        if (error) *error = [self failure:NSFileReadCorruptFileError url:url];
        return nil;
    }
    if (document.isLocked || !document.allowsPrinting) {
        if (error) *error = [self failure:NSFileReadNoPermissionError url:url];
        return nil;
    }
    if (!document.pageCount) {
        if (error) *error = [self failure:NSFileReadCorruptFileError url:url];
        return nil;
    }
    NSPrintOperation *operation = [document printOperationForPrintInfo:[NSPrintInfo.sharedPrintInfo copy]
                                                          scalingMode:kPDFPrintPageScaleDownToFit
                                                           autoRotate:YES];
    if (!operation) {
        if (error) *error = [self failure:NSFileReadCorruptFileError url:url];
        return nil;
    }
    operation.jobTitle = url.lastPathComponent;
    operation.showsPrintPanel = YES;
    return operation;
}

// Keep each original document's page sizes and annotations. Cancel stops the
// rest of the selection. Never send a job without an explicit confirmation.
+ (OSStatus)runSelection:(NSAppleEventDescriptor *)selection
                 present:(BOOL (^)(NSPrintOperation *))present
                   error:(NSError *__strong *)error {
    BOOL list = selection.descriptorType == typeAEList;
    NSInteger count = list ? selection.numberOfItems : 1;
    if (!selection || count < 1) return errAEParamMissed;
    for (NSInteger index = 1; index <= count; index++) {
        @autoreleasepool {
            NSAppleEventDescriptor *item = list ? [selection descriptorAtIndex:index] : selection;
            NSError *failure = nil;
            NSPrintOperation *operation = [self operationForURL:item.fileURLValue error:&failure];
            if (!operation) {
                if (error) *error = failure;
                return errAEEventFailed;
            }
            if (!present(operation)) return userCanceledErr;
        }
    }
    return noErr;
}

// The PDF paths only live in this process, in a volatile domain shared with
// the Rust UI on the main thread. The preference itself persists across launches.
+ (OSStatus)queueForEditor:(NSAppleEventDescriptor *)selection error:(NSError **)error {
    BOOL list = selection.descriptorType == typeAEList;
    NSInteger count = list ? selection.numberOfItems : 1;
    if (!selection || count < 1) return errAEParamMissed;
    NSMutableArray *paths = [NSMutableArray arrayWithCapacity:count];
    for (NSInteger index = 1; index <= count; index++) {
        NSAppleEventDescriptor *item = list ? [selection descriptorAtIndex:index] : selection;
        NSURL *url = item.fileURLValue;
        if (![self isPrintableFile:url error:error] || !url.path.length) return errAEEventFailed;
        [paths addObject:url.path];
    }
    NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
    NSString *domain = @"PdfCraftPendingFinderPrint";
    NSArray *pending = [defaults volatileDomainForName:domain][@"batches"] ?: @[];
    [defaults removeVolatileDomainForName:domain];
    [defaults setVolatileDomain:@{@"batches": [pending arrayByAddingObject:paths]} forName:domain];
    // Wake a running winit window. At launch the first frame drains the queue.
    for (NSWindow *window in NSApp.windows) {
        if (!window.canBecomeMainWindow) continue;
        if (window.miniaturized) [window deminiaturize:nil];
        [window.contentView setNeedsDisplay:YES];
    }
    return noErr;
}

+ (BOOL)useEditorForSender:(NSString *)identifier {
    return [identifier isEqualToString:@"com.apple.finder"]
        && [NSUserDefaults.standardUserDefaults boolForKey:@"PdfCraftPrintFromFinder"];
}

+ (void)printDocuments:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    // runOperation spins a nested AppKit loop. Do not stack print dialogs.
    if (presenting) {
        [reply setParamDescriptor:[NSAppleEventDescriptor descriptorWithInt32:errAEEventFailed] forKeyword:keyErrorNumber];
        return;
    }
    presenting = YES;
    NSError *error = nil;
    NSAppleEventDescriptor *selection = [event paramDescriptorForKeyword:keyDirectObject];
    pid_t pid = [event attributeDescriptorForKeyword:keySenderPIDAttr].int32Value;
    NSRunningApplication *sender = pid > 0 ? [NSRunningApplication runningApplicationWithProcessIdentifier:pid] : nil;
    BOOL inEditor = [self useEditorForSender:sender.bundleIdentifier];
    OSStatus status = inEditor
        ? [self queueForEditor:selection error:&error]
        : [self runSelection:selection present:^BOOL(NSPrintOperation *operation) { return [operation runOperation]; } error:&error];
    if (error) [[NSAlert alertWithError:error] runModal];
    if (status != noErr) {
        [reply setParamDescriptor:[NSAppleEventDescriptor descriptorWithInt32:status] forKeyword:keyErrorNumber];
    }
    presenting = NO;

    // A print-only launch has no editor yet. Finish before winit creates one.
    // Once launched, leave every window and all unsaved work alone.
    if (launching && !(inEditor && status == noErr)) [NSApp terminate:nil];
}

@end
