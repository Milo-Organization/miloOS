# Changelog

Versions are named after the year and the month. Older ones had ordinary numbers.

## 26.12

The first version for unoKernel 1.5.0, which it needs.

### New

- **Users.** The top folder `/` is now the folder of the user who has signed in, so everyone has their own files and records.
- **USB sticks and SD cards** are in `/drives`, and all verbs for files work on them.
- `lookup` finds the address of a name, such as `example.com`.
- miloOS says so when something belongs to someone else and needs root.

### Changed

- Versions are the year and the month from now on. This one follows 0.2.0.
- miloOS is under the Apache License 2.0.

### Coming from 0.2.0

unoKernel moves your files into the folder of the first user, so they are at the same place in miloOS as before. Older versions of unoKernel know nothing about users, so do not go back after that.

## 0.2.0

- Files and folders are in unoFS, the file system of unoKernel, and still there after a restart.
- Records get saved whenever they change.
- New verbs: `space`, `beep`, `volume`, `network`, `ping` and `mouse`.
- unoKernel can start miloOS by itself, and shows its logo in the meantime.

## 0.1.0

- The core: records with tags, verbs in plain English, files and folders, an editor, scripts, variables and jobs in the background.
