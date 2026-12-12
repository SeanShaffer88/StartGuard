# Roadmap

StartGuard is a Windows prototype for reviewing startup apps, services, and scheduled tasks. It has no published app download. The project has tested its core logic, but it has not verified the window or system changes on Windows.

## Before a public build

- Check that the app lists startup items correctly and gives useful instructions when the required WinRecovery library is missing or incompatible.
- In a disposable Windows test, confirm that the app makes no changes when a restore point or undo record cannot be saved.
- Test undo with harmless sample items, including an interrupted batch and a restart. Check that the app does not guess how to restore an item that changed outside StartGuard.

[Setup and verification status](README.md)
