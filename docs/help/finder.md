# Set ZIP defaults in Finder
If a ZIP still opens in Archive Utility, check whether you changed the default for all ZIP files or assigned an app to one file.

## Make Archi the default
1. Launch the copy in Applications. Press ⌘, and choose Finder.
2. Find .zip under Default applications. Click Use Archi and accept the macOS prompt. This applies immediately, even if you cancel Settings.
3. Click Refresh Status. Double-click a different ZIP in Finder to check the result. Check the Finder opening preference if you wanted to browse but extraction started automatically.

![finder]

## Use Finder instead
Select a ZIP in Downloads and press ⌘I. Expand Open with, choose Archi, click Change All and confirm. To undo the change, repeat with Archive Utility. You can keep both applications installed.

## One file still behaves differently
Always Open With in the Other dialog applies to that file. A file-specific choice can override the ZIP default. Use Get Info on that file to inspect its choice.

If Finder reports error 2, it could not locate a required item. This alone does not establish corruption. Download cloud files fully, check that the volume is connected and try a local copy in Downloads. Use the type-wide setting above. If you see another copy of Archi, eject the installer and select the copy in Applications.

## Enable right-click actions
Open System Settings → Keyboard → Keyboard Shortcuts → Services. Enable the Archi actions you use. In Finder, select an archive and look under Services for Extract Here, Extract to Folder or Test Archive. Select files or folders for Compress to ZIP or Compress with Options. Services work independently of the default application.
