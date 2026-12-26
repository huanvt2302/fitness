# Plan

- `Field` gets `bare`: no frame, a label that is only heard, and it grows with its text. The focus ring of the app stays.
- A `Choice` of the router can carry `hint` and `chosen`. `QuestionDialog` then shows rows with a check mark, so the back gesture and the focus work as in every sheet.
- The audience and the group become one question in `Compose`. A post for a group without a group cannot be made any more; Rust and the server still refuse it.
- `EditPost` keeps the list, because it also explains audiences that changed on another phone.
- `formatAgo` uses the language data of the WebView. A server clock up to five minutes ahead counts as now.
- No new command, table, permission or library.
