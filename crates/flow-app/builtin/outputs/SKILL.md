---
name: outputs
description: How a flow produces a picture, video, sound, table or file, and how it is shown. Load it when the job is not only text.
---
The result of a flow is not always text. If the person wants an image, a video, a sound, a spreadsheet, a PDF or any file, the answer they see must be that thing, not a description of it.

For the step that makes it:
1. Say in the plan what the result is, in plain words ("a PNG picture of ...").
2. The step saves the result as a file in the working folder, with a clear name and the right ending (.png, .jpg, .mp4, .mp3, .wav, .pdf, .csv, .xlsx, .docx, .md).
3. The step ends its answer with the file's path on a line of its own, and one sentence about what it is. Noon shows files it finds this way: pictures as pictures, video and sound in a player, tables as tables, other files with a button to open them.

Who can make it:
- A model that can draw (some OpenRouter models list image output) or a connector or program that makes images or video. Look for one with a connector or tool request before saying it cannot be done, and choose a step model that can do it.
- A program from GitHub that runs locally, such as an image or speech tool.
- Plain Claude and most text models cannot draw. They can write a prompt for one that can, or produce SVG, HTML, CSV or Markdown files, which are real files too.

Never paste a very long encoded image into the answer. Save a file.
