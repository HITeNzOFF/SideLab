# Contributing to SideLab

Use a local development copy with its own writable `work` directory. Run the [Windows and guest checks](README.md#upgrade-and-build) for the components you change. Include a regression test with a temporary fixture for behavior changes.

Keep the main desktop available. Test GUI automation on a private desktop with a disposable application. Use temporary client profiles. Check cancellation, revoked permissions and stale handles. Verify that a failed private launch never falls back to the main desktop.

For a pull request, describe the user-visible change, commands you ran and anything you could not verify. Keep binaries, caches, personal paths and client profiles out of the diff. Use synthetic data for screenshots.
