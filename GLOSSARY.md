# Glossary

**Marker**: a word in capitals, such as `TODO`, that is the first word of a comment, with its fields and title.

**Defer date**: the day to look at a marker again.

**Due date**: the last day before a marker counts as overdue.

**Overdue**: a marker whose due date is over.

**Ready**: a marker whose defer date has come and whose due date is not over. With only `due=`, it is ready the marker's `due_days` before that date.

**Unscheduled**: a marker with no date.

**Deferred**: a marker whose defer date has not come.

**Status**: what a marker is today: a syntax error, overdue, ready, unscheduled or deferred.

**Project**: a folder of a repository that `projects` in `nondum.toml` names, such as one service of a monorepo.

**View**: a name in `nondum.toml` for a set of filters and a layout of `list`.

**Default view**: the view that `list` uses when you name none.
