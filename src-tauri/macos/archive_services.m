#import <AppKit/AppKit.h>
#import <QuickLookUI/QuickLookUI.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <objc/runtime.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

extern void archive_app_receive_service_paths(const char *action, const char *paths_json);
extern bool archive_app_should_terminate(void);

@interface ArchiveAppServiceProvider : NSObject
- (void)archiveExtractHere:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error;
- (void)archiveExtractToFolder:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error;
- (void)archiveTest:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error;
- (void)archiveCompressZip:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error;
- (void)archiveCompressOptions:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error;
@end

@interface ArchiveAppPreviewProvider : NSObject <QLPreviewPanelDataSource>
@property(nonatomic, strong) NSURL *URL;
@end

@implementation ArchiveAppPreviewProvider

- (NSInteger)numberOfPreviewItemsInPreviewPanel:(QLPreviewPanel *)panel {
  return self.URL == nil ? 0 : 1;
}

- (id<QLPreviewItem>)previewPanel:(QLPreviewPanel *)panel previewItemAtIndex:(NSInteger)index {
  return self.URL;
}

@end

@implementation ArchiveAppServiceProvider

- (void)submit:(NSPasteboard *)pasteboard action:(NSString *)action error:(NSString **)error {
  NSArray<NSURL *> *urls = [pasteboard
      readObjectsForClasses:@[ [NSURL class] ]
                    options:@{NSPasteboardURLReadingFileURLsOnlyKey : @YES}];

  NSMutableArray<NSString *> *paths = [NSMutableArray arrayWithCapacity:urls.count];
  for (NSURL *url in urls) {
    if (url.isFileURL && url.path != nil) {
      [paths addObject:url.path];
    }
  }

  // A one-way Service caller may never display the AppKit error. Forward
  // the empty selection too, so Archi can explain what happened on launch.
  if (paths.count == 0 && error != NULL) {
    *error = @"Archi did not receive any valid file URLs.";
  }

  NSData *jsonData = [NSJSONSerialization dataWithJSONObject:paths options:0 error:nil];
  NSString *json = [[NSString alloc] initWithData:jsonData encoding:NSUTF8StringEncoding];
  archive_app_receive_service_paths(action.UTF8String, json.UTF8String);
}

- (void)archiveExtractHere:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error {
  [self submit:pasteboard action:userData error:error];
}

- (void)archiveExtractToFolder:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error {
  [self submit:pasteboard action:userData error:error];
}

- (void)archiveTest:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error {
  [self submit:pasteboard action:userData error:error];
}

- (void)archiveCompressZip:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error {
  [self submit:pasteboard action:userData error:error];
}

- (void)archiveCompressOptions:(NSPasteboard *)pasteboard userData:(NSString *)userData error:(NSString **)error {
  [self submit:pasteboard action:userData error:error];
}

@end

void archive_app_register_services(void) {
  static ArchiveAppServiceProvider *provider;
  provider = [[ArchiveAppServiceProvider alloc] init];
  NSApp.servicesProvider = provider;
  NSUpdateDynamicServices();
}

static NSApplicationTerminateReply archive_app_terminate_reply(__unused id self, __unused SEL _cmd,
                                                                __unused NSApplication *sender) {
  return archive_app_should_terminate() ? NSTerminateNow : NSTerminateCancel;
}

// The application delegate belongs to the windowing library and does not implement
// applicationShouldTerminate:, so Cmd+Q, the Dock's Quit, and logout would end a running
// job without asking. Add the method to that delegate.
void archive_app_install_quit_guard(void) {
  id delegate = NSApp.delegate;
  if (delegate == nil) {
    return;
  }
  if (class_addMethod([delegate class], @selector(applicationShouldTerminate:),
                      (IMP)archive_app_terminate_reply, "Q@:@")) {
    // AppKit records which delegate methods exist when the delegate is assigned.
    NSApp.delegate = nil;
    NSApp.delegate = delegate;
  }
}

void archive_app_quick_look(const char *path) {
  NSString *filePath = [[NSString alloc] initWithUTF8String:path];
  if (filePath == nil) {
    return;
  }
  dispatch_async(dispatch_get_main_queue(), ^{
    static ArchiveAppPreviewProvider *provider;
    if (provider == nil) {
      provider = [[ArchiveAppPreviewProvider alloc] init];
    }
    provider.URL = [NSURL fileURLWithPath:filePath];
    QLPreviewPanel *panel = [QLPreviewPanel sharedPreviewPanel];
    panel.dataSource = provider;
    panel.currentPreviewItemIndex = 0;
    [panel reloadData];
    [panel makeKeyAndOrderFront:nil];
  });
}

char *archive_app_icon_data_url(const char *key) {
  NSString *value = [NSString stringWithUTF8String:key];
  UTType *type = [value isEqualToString:@"__folder__"]
      ? UTTypeFolder
      : [UTType typeWithFilenameExtension:value];
  NSImage *icon = [[NSWorkspace sharedWorkspace]
      iconForContentType:(type != nil ? type : UTTypeData)];
  NSRect rect = NSMakeRect(0, 0, 32, 32);
  CGImageRef image = [icon CGImageForProposedRect:&rect context:nil hints:nil];
  if (image == nil) {
    return NULL;
  }
  NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithCGImage:image];
  NSData *png = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
  NSString *base64 = [png base64EncodedStringWithOptions:0];
  NSString *url = [@"data:image/png;base64," stringByAppendingString:base64];
  return strdup(url.UTF8String);
}

void archive_app_free_string(char *value) {
  free(value);
}

// Query the actual handler URL so another copy with the same bundle ID
// can be distinguished from the running app.
char *archi_handler_info(const char *extension) {
  @autoreleasepool {
    UTType *type = [UTType typeWithFilenameExtension:[NSString stringWithUTF8String:extension]];
    NSWorkspace *ws = NSWorkspace.sharedWorkspace;
    NSURL *app = type ? [ws URLForApplicationToOpenContentType:type] : nil;
    NSBundle *ours = NSBundle.mainBundle;
    BOOL sameID = app && [[[NSBundle bundleWithURL:app] bundleIdentifier] isEqual:ours.bundleIdentifier];
    BOOL current = sameID && [app.URLByResolvingSymlinksInPath isEqual:ours.bundleURL.URLByResolvingSymlinksInPath];
    BOOL specific = type && type.declared && ![type isEqual:UTTypeArchive] && ![type isEqual:UTTypeData];
    NSDictionary *info = @{
      @"name": app ? [NSFileManager.defaultManager displayNameAtPath:app.path] : @"No default",
      @"current": @(current), @"otherCopy": (sameID && !current) ? @YES : @NO,
      @"canChange": (specific && [ours.bundlePath isEqualToString:@"/Applications/Archi.app"]) ? @YES : @NO
    };
    NSData *json = [NSJSONSerialization dataWithJSONObject:info options:0 error:nil];
    if (!json) return NULL;
    return strdup([[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding].UTF8String);
  }
}

// Called only from a blocking worker. Keep the UI thread available for
// the macOS permission sheet and its asynchronous completion.
// Return only a status code. NSError descriptions may include private paths.
int archi_use_for_type(const char *extension) {
  @autoreleasepool {
    if (NSThread.isMainThread) return -1;
    UTType *type = [UTType typeWithFilenameExtension:[NSString stringWithUTF8String:extension]];
    NSBundle *ours = NSBundle.mainBundle;
    if (!type.declared || [type isEqual:UTTypeArchive] || [type isEqual:UTTypeData] ||
        ![ours.bundlePath isEqualToString:@"/Applications/Archi.app"]) return -1;
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    __block int result = -1;
    dispatch_async(dispatch_get_main_queue(), ^{
      [NSWorkspace.sharedWorkspace setDefaultApplicationAtURL:ours.bundleURL toOpenContentType:type
        completionHandler:^(NSError *error) {
          if (!error) result = 0;
          else if (([error.domain isEqualToString:NSCocoaErrorDomain] && error.code == NSUserCancelledError) ||
                   ([error.domain isEqualToString:NSOSStatusErrorDomain] && error.code == -128)) result = -3;
          else if ([error.domain isEqualToString:NSPOSIXErrorDomain] && error.code == ENOENT) result = -4;
          else if (([error.domain isEqualToString:NSPOSIXErrorDomain] && (error.code == EPERM || error.code == EACCES)) ||
                   ([error.domain isEqualToString:NSCocoaErrorDomain] && error.code == NSFileWriteNoPermissionError)) result = -5;
          else result = -6;
          dispatch_semaphore_signal(done);
        }];
    });
    return dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 90 * NSEC_PER_SEC)) == 0 ? result : -2;
  }
}

// AppKit matches the printable question mark. A shifted slash accelerator
// otherwise competes with the unshifted Keyboard Shortcuts command.
void archi_install_help_shortcut(void) {
  for (NSMenuItem *menu in NSApp.mainMenu.itemArray) {
    NSMenuItem *help = [menu.submenu itemWithTitle:@"Archi Help"];
    if (help) {
      help.keyEquivalent = @"?";
      help.keyEquivalentModifierMask = NSEventModifierFlagCommand;
      // Handle layouts which deliver the base slash plus Shift before
      // AppKit dispatches the unshifted shortcut to the menu.
      [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown handler:^NSEvent *(NSEvent *event) {
        NSEventModifierFlags flags = event.modifierFlags;
        if (!(flags & NSEventModifierFlagCommand) ||
            (flags & (NSEventModifierFlagControl | NSEventModifierFlagOption))) return event;
        NSString *key = event.charactersIgnoringModifiers;
        if ([key isEqualToString:@"?"] ||
            ((flags & NSEventModifierFlagShift) && [key isEqualToString:@"/"])) {
          if (!event.isARepeat) [NSApp sendAction:help.action to:help.target from:help];
          return nil;
        }
        return event;
      }];
      return;
    }
  }
}
