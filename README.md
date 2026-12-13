# Christmas Tree: a SolidCraft plugin

Makes a flat Christmas tree (lying in XY, ready to cut from a board) from a dialog with live preview.
Installed in SolidCraft as **Christmas tree** in the Model tab's Plugins group.

| Field | What it does |
|---|---|
| Height, Width, Board thickness | Overall size in mm |
| Branches per side | 2 to 25 |
| Droop (%) | How far the branch tips hang |
| Gap depth (%) | How deep the gaps between branches cut in |
| Needles per branch | 0 to 3 points under each branch |
| Irregularity (%), Variation number | 0 % is symmetric; change the number for another tree |
| Stars, Star height | Four-point cut-outs; fewer are made if they do not fit |
| Trunk height, Trunk width | Height 0 gives a flat foot to stand on |

For CNC: export the `Tree outline` sketch as DXF (true arcs and lines). The router bit rounds the
inner corners to its own radius.

Each run adds a new tree at the origin; move one before making the next.

## Install

In SolidCraft: **Preferences › Plugins › Install from URL…**, paste
`bnegt/solidcraft-christmas-tree`, review and install. It asks for no permissions.

## Build from source

```sh
./build.sh      # Docker; writes christmas-tree.zip
solidcraft-cli --keep-plugin-approvals exec plugin.install \
  '{"path":"'"$PWD"'/christmas-tree.zip","replace":true,"approve":{"command_groups":[]}}'
cargo test      # 600 random settings: no outline may cross itself
```

`src/tree.rs` is the geometry, `src/plugin.rs` the SolidCraft side,
`package/christmas-tree/plugin.json` the dialog.

`wit/plugin.wit` is the plugin interface from [SolidCraft](https://github.com/tangency-labs/solidcraft) v0.61.0 (MIT OR Apache-2.0).

## License

MIT, see [LICENSE](LICENSE).
