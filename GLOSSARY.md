# Project Dashboard

A personal Windows desktop app that keeps a catalog of one person's project folders scattered across their machine, so they can find, understand, and resume any of them.

## Language

**Project**:
A folder on disk that the owner considers one piece of work: either a git repository found automatically, or any folder added by hand.
_Avoid_: Repo (a Project need not be a git repository), workspace, folder

**Catalog**:
The app's own record of every known Project and what the owner has said about it. Reflects the disk; never changes it.
_Avoid_: Database, index, library

**Project Status**:
Where a Project stands in the owner's life: active, paused, done, or abandoned.
_Avoid_: State, stage

**Last Activity**:
The most recent moment the owner worked on a Project.
_Avoid_: Last modified, updated at

**Scan Root**:
A folder the owner names as a place where Projects live; git repositories beneath it are discovered automatically.
_Avoid_: Watch folder, source, location

**Tag**:
A free-form label the owner attaches to a Project; a Project may carry many.
_Avoid_: Category, group, folder

**Missing**:
A Project whose folder no longer exists where the Catalog last saw it. It keeps its place in the Catalog until relocated or removed.
_Avoid_: Deleted, broken, orphaned
