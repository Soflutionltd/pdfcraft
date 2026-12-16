// Exercise Apple's real descriptors and PDFKit operations. Intercept the last
// step so a test can never display the panel or send work to a printer.
#import "../../src/finder_print.m"

static void check(BOOL condition, const char *reason) {
    if (!condition) {
        fprintf(stderr, "%s\n", reason);
        exit(1);
    }
}

static NSAppleEventDescriptor *sample(NSURL *directory, NSString *name) {
    NSURL *url = [directory URLByAppendingPathComponent:name];
    PDFDocument *document = [PDFDocument new];
    [document insertPage:[PDFPage new] atIndex:0];
    check([document writeToURL:url], "failed to create the test PDF");
    return [NSAppleEventDescriptor descriptorWithFileURL:url];
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        check(argc == 2, "expected a private temporary directory");
        [NSApplication sharedApplication];
        NSURL *directory = [NSURL fileURLWithPath:@(argv[1]) isDirectory:YES];
        NSAppleEventDescriptor *first = sample(directory, @"First document.pdf");
        NSAppleEventDescriptor *second = sample(directory, @"Deuxième.pdf");
        NSAppleEventDescriptor *selection = NSAppleEventDescriptor.listDescriptor;
        [selection insertDescriptor:first atIndex:1];
        [selection insertDescriptor:second atIndex:2];

        NSMutableArray<NSString *> *jobs = [NSMutableArray array];
        __block BOOL confirm = YES;
        BOOL (^record)(NSPrintOperation *) = ^BOOL(NSPrintOperation *operation) {
            check(operation.showsPrintPanel, "the print panel must never be bypassed");
            // File URLs may return canonically decomposed names on macOS.
            [jobs addObject:operation.jobTitle.precomposedStringWithCanonicalMapping];
            return confirm;
        };
        NSError *error = nil;
        check([PdfCraftFinderPrint runSelection:second present:record error:&error] == noErr, "single file");
        check([jobs isEqualToArray:@[@"Deuxième.pdf"]], "single file name");
        [jobs removeAllObjects];
        check([PdfCraftFinderPrint runSelection:selection present:record error:&error] == noErr, "batch");
        check([jobs isEqualToArray:@[@"First document.pdf", @"Deuxième.pdf"]], "selection order");
        [jobs removeAllObjects];
        confirm = NO;
        check([PdfCraftFinderPrint runSelection:selection present:record error:&error] == userCanceledErr, "cancel");
        check(jobs.count == 1 && !error, "cancel must stop the batch without an error dialog");

        [jobs removeAllObjects];
        check([PdfCraftFinderPrint runSelection:NSAppleEventDescriptor.listDescriptor present:record error:&error] == errAEParamMissed,
              "empty selection");
        NSAppleEventDescriptor *folder = [NSAppleEventDescriptor descriptorWithFileURL:directory];
        check([PdfCraftFinderPrint runSelection:folder present:record error:&error] == errAEEventFailed && error, "directory");
        check([PdfCraftFinderPrint runSelection:folder present:record error:NULL] == errAEEventFailed, "optional error output");
        NSURL *locked = [directory URLByAppendingPathComponent:@"Locked.pdf"];
        PDFDocument *protected = [[PDFDocument alloc] initWithURL:first.fileURLValue];
        check([protected writeToURL:locked withOptions:@{PDFDocumentOwnerPasswordOption: NSUUID.UUID.UUIDString,
                                                          PDFDocumentUserPasswordOption: NSUUID.UUID.UUIDString}], "locked fixture");
        error = nil;
        check([PdfCraftFinderPrint runSelection:[NSAppleEventDescriptor descriptorWithFileURL:locked] present:record error:&error]
              == errAEEventFailed && error.code == NSFileReadNoPermissionError, "locked PDF");
        NSURL *invalid = [directory URLByAppendingPathComponent:@"Invalid.pdf"];
        check([@"invalid" writeToURL:invalid atomically:YES encoding:NSUTF8StringEncoding error:NULL], "invalid fixture");
        error = nil;
        check([PdfCraftFinderPrint runSelection:[NSAppleEventDescriptor descriptorWithFileURL:invalid] present:record error:&error]
              == errAEEventFailed && error.code == NSFileReadCorruptFileError, "malformed PDF");
        check(!jobs.count, "invalid input reached the printer");

        // Use the test process's registration domain, without saving a preference.
        NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
        NSString *domain = @"PdfCraftPendingFinderPrint";
        check(![PdfCraftFinderPrint useEditorForSender:@"com.apple.finder"], "the default is the macOS panel");
        [defaults registerDefaults:@{@"PdfCraftPrintFromFinder": @YES}];
        check([PdfCraftFinderPrint useEditorForSender:@"com.apple.finder"], "Finder opt-in");
        check(![PdfCraftFinderPrint useEditorForSender:@"com.example.Other"], "other senders keep the native panel");
        check(![PdfCraftFinderPrint useEditorForSender:nil], "unknown senders keep the native panel");
        error = nil;
        check([PdfCraftFinderPrint queueForEditor:selection error:&error] == noErr && !error, "queue selected PDFs");
        NSArray *batches = [defaults volatileDomainForName:domain][@"batches"];
        check(batches.count == 1 && [batches.firstObject isEqualToArray:@[first.fileURLValue.path, second.fileURLValue.path]],
              "the editor receives only the selected paths in order");
        check(![defaults persistentDomainForName:domain], "no document paths on disk");
        [defaults removeVolatileDomainForName:domain];
    }
    return 0;
}
