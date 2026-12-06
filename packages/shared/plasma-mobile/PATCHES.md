# plasma-mobile patches

Applied on top of v6.8.4. Each one is a fix from upstream's Plasma/6.8 branch that landed after
the 6.8.4 tag, taken verbatim, so all of them go away with 6.8.5. Numbers are never reused.

- `0001-taskswitcher-work-around-qt-6.12.patch`: upstream 8e8ad172b. With Qt 6.12, which the base
  carries, the task switcher doesn't load. This drops the type on one function argument in
  TaskList.qml that Qt 6.12 trips over.
