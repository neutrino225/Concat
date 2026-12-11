# Concat for AI agents (MCP)

Concat ships an [MCP](https://modelcontextprotocol.io) server inside the app. An agent - Claude Code, Claude Desktop, or any other MCP client - starts it as `concat --mcp` and can then create projects, import media, cut, add titles and captions, keyframe, apply effects, look at frames and export, with the same edit commands the window uses. Nothing extra to install.

## Set it up

Point your client at the Concat binary with the one argument `--mcp`.

| System | Command |
| --- | --- |
| macOS | `/Applications/Concat.app/Contents/MacOS/concat` |
| Windows (installed for you) | `%LOCALAPPDATA%\Programs\Concat\concat.exe` |
| Windows (installed for everyone, or the .msi) | `C:\Program Files\Concat\concat.exe` |
| Linux (.deb, .rpm, Arch) | `/usr/bin/concat` |
| Linux (AppImage) | the `.AppImage` file itself |

**Claude Code:**

```sh
claude mcp add concat -- /Applications/Concat.app/Contents/MacOS/concat --mcp
```

**Claude Desktop** (Settings > Developer > Edit Config, `claude_desktop_config.json`), and most other clients, which take the same shape:

```json
{
  "mcpServers": {
    "concat": {
      "command": "/Applications/Concat.app/Contents/MacOS/concat",
      "args": ["--mcp"]
    }
  }
}
```

On Windows, write the path with doubled backslashes in JSON: `"C:\\Program Files\\Concat\\concat.exe"`.

## How it reaches Concat

`concat --mcp` works one of two ways, and the `concat_version` tool says which (`mcp.mode`):

- **Through the window** (`window`). When Concat is open with **Settings > Automation > Scripts and apps** on, the window writes where its server is, and its token, to `automation.json` in Concat's config folder (readable only by you). The MCP server finds it and goes through the window's server. This is the safer way while you are editing: the agent cannot open the project you have on screen and save over it, and exports take turns with yours.
- **On its own** (`headless`). Otherwise the MCP server runs Concat's engine itself, with no window. Nothing has to be open. Every Concat process locks the project folders it has open (`concat.lock`, let go on close or when the process dies), so a project open in the window is refused here with a note to turn on Automation and use `--mcp window`, and the window refuses a project an agent has open.

Choose explicitly with `--mcp window` (fail rather than run on its own) or `--mcp headless`; the default is `--mcp auto`. To reach a server elsewhere, set `CONCAT_API_ADDRESS` (e.g. `127.0.0.1:7420`) and `CONCAT_API_TOKEN` in the client's `env` for the server.

Either way the agent writes files - projects, exports, frames - only under your home folder. Set `CONCAT_MCP_ROOTS` (a path list, `:`-separated, `;` on Windows) to allow other folders in headless mode.

The agent edits projects of its own; it does not edit the project open in the window while you watch. That ("live mode") is planned in [#337](https://github.com/jub0t/Concat/issues/337).

## What the agent can do

Tools are named for what they do, and their argument schemas are generated from the Concat API's own types, so they carry the same limits and descriptions the engine does.

| Area | Tools |
| --- | --- |
| Projects | `project_list`, `project_create`, `project_open`, `project_save`, `project_close`, `project_set_video` |
| Reading | `timeline_read` (compact: lanes, clips in time order, media, ids), `project_get` (everything), `concat_version` |
| Media | `media_probe`, `media_import` |
| Editing | `clip_add`, `clips_add_sequence`, `clip_trim`, `clips_split`, `clips_move`, `clips_move_to_new_lane`, `clips_remove`, `clip_update`, `clip_transform`, `clip_speed`, `clip_frame`, `track_add`, `timeline_linkage` |
| Picture | `clip_masks`, `mask_key_set`, `clip_stabilize`, `timeline_background` |
| Titles and captions | `title_add`, `shapes_list` (the Stickers cards and the style each places), `title_style_words` (some words in another colour, weight, size...), `title_clear_word_styles`, `captions_add` (on a caption lane of their own; restyle them all with `edit_apply` and `setCaptionLook`) |
| Keyframes and effects | `keyframe_set`, `keyframe_clear`, `effects_list`, `effect_layer_add`, `effect_key_set` |
| Anything else | `edit_apply` (any edit command, or a batch of them as one undo step), `edit_undo`, `edit_redo` |
| Vertical Shorts | `shorts_create` (a stretch of the edit as a 9:16 timeline of its own, laid out, or given a template's whole look and a hook), `shorts_templates` (the Short templates: Warzone, Gameplay, Cinematic, Full frame and the user's own), `shorts_save_template` (a clip's layout and looks saved as a template), `shorts_layout` (`crop` a landscape clip to fill a 9:16 frame, `fit` at any size over a blurred, ambient or solid-colour fill with an optional line round it, or `off`; many clips as one undo), `shorts_pan` (glide or cut the crop window across the picture), `shorts_hook` (a big title over the first seconds, in the room above the picture), `shorts_window` (read a clip's layout and window back) |
| Templates | `template_list`, `template_instantiate` |
| Export | `export_start` (the timeline showing, or `timeline` and `from`/`to` for one timeline or a stretch), `export_status`, `export_wait` (with progress), `export_cancel` |
| Looking | `preview_frame` (the composited frame as an image), `project_cover` (the project's cover as a PNG), `clips_bounds` (where each title and shape is drawn) |

To cut a YouTube Short or a Reel from landscape footage: `project_set_video` to 1080x1920, `shorts_layout` with `{"kind": "crop"}` on every gameplay clip (centred, the crosshair), `shorts_pan` where the action moves (`x`, `y` are the window's centre as shares of the picture as cropped, so `x: 0.8` is near its right edge; a window past the edge is held at it), then `preview_frame` to look.

To cut several Shorts from one landscape edit and keep the edit as it is: `shorts_create` with `from` and `to` for each highlight (it answers with the new timeline's id as `createdId`, its clips already cropped), `shorts_pan` on that timeline's clips where needed, then `export_start` with `timeline` set to it. Only that Short is rendered, in its own 9:16 frame. To give every Short the same look, pass `template` (for example `"warzone"`) and `hookText` to `shorts_create` instead of `layout`. `export_start` with just `from` and `to` renders a stretch of whatever timeline it names, as it is.

The Shorts queue is the window's list of Shorts waiting to be finished. `shorts_create` with `queue: true` makes the Short into it without showing it, so the timeline showing stays the edit. The queue is in the project as `view.queue` (in `project_get`'s `project`), in order: `[{"timeline": "tl5", "status": "todo", "from": {"timeline": "tl1", "at": <ticks>}, "hook": "c9", "template": "warzone"}]`, where `status` is `todo`, `ready` or `exported` and `from`, `hook` and `template` are there only when known. `edit_apply` with `{"op": "setShortStatus", "timelineId": "tl5", "status": "ready"}` sets a status; like showing a timeline, it is not an undo step. An `export_start` of a queued Short marks it `exported` once `export_wait` or `export_status` sees the file written, and any later edit of the Short puts it back to `todo`. Deleting a Short's timeline takes it out of the queue.

Edits stay in memory until `project_save`, as in the window. Times are seconds; a keyframe's position is a fraction of its clip (0 to 1); sizes and offsets are fractions of the frame.

## Protocol

MCP over stdio, newline-delimited JSON-RPC 2.0. Both protocol eras are served: the `initialize` handshake (2025-11-25, 2025-06-18, 2025-03-26, 2024-11-05) and the per-request `_meta` of 2026-07-28 with `server/discover`. `ping`, `tools/list`, `tools/call`, progress notifications for `export_wait`, and `notifications/cancelled` are supported. Standard output carries only protocol; the server logs to standard error.

For scripts that do not speak MCP, the same API is served as JSON-RPC lines on a socket from Settings > Automation; see [the developer docs](https://concatapp.com/docs).
