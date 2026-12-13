# Game mod validation

Select a specific mod directory within the project. Exclude full drives, entire MO2 collections, account directories, and secrets. Run Check-Lab.ps1 -Path <folder> -Profile Skyrim or RimWorld before and after edits with the same path and profile. Auto selects a profile based on file names. Checks run locally by default.

Review current.json in the reported directory after a failure. Confirm the project and timestamp. Explain empty selections and skipped files. Static checks do not establish compilation success, conflict resolution, or in-game behavior.

RimWorld checks include XML syntax. Skyrim checks include translation tables, SWF files, and DLL headers. Each *_russian.txt file uses a neighboring *_english.txt reference when available. External references use -Originals @{'example_russian.txt'='C:\References\example_english.txt'}. Missing originals result in a skipped comparison.
