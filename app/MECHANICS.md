# Strata Studio – mechanics sheet

Rules and values the rebuild follows, with where each came from in the original
(`surpac2.exe`, 64-bit, stripped; decompiled with Ghidra in Deep mode) or its own
help files and message catalogue (`share/refman`, `share/msg/default`).
"Estimated" means it was looked for and not found, so a reasonable value was chosen.

## String files (.str)

| Rule | Value | Source |
|---|---|---|
| Point record | `string, Y, X, Z[, D1, D2 ...]` written as `%d, %.3f, %.3f, %.3f` (`, %s` when descriptions exist) | writer `0x140113600` (format strings at `0x142b933a0`, `0x142b93380`); field order from help *File Formats* |
| Coordinate precision | 3 decimals | `0x140113600` |
| Header line | location, date, (blank), purpose, styles file | help *File Formats*; `0x1402b3ff0` writes `name,date,,` |
| Axis line | `0, y1, x1, z1, y2, x2, z2` | help *File Formats*; `0x1402b3ff0` |
| End of segment | `0, 0.000, 0.000, 0.000,` | `0x1402b3ff0` (string at `0x142bb6060`) |
| End of file | `0, 0.000, 0.000, 0.000, END` | `0x1402b3ff0` (string at `0x142bb6078`) |
| String numbers | 1 – 32000 | help *File Formats* |
| Description fields | up to 100 (D1…D100), kept as text | help *File Formats* |
| A segment is closed | first point equals last point (tolerance 0.0005 m, estimated) | help (closed = repeated first point); tolerance estimated |
| Write order | ascending string number, segments keep their order | estimated |
| Date format | `8-Feb-94` style | help *File Formats* sample header |

## DTM files (.dtm)

| Rule | Value | Source |
|---|---|---|
| Header | name of the string file holding the points, optional checksum | help *File Formats* |
| Checksum | not written (the format allows leaving it out) | algorithm unknown – estimated |
| Point numbering | every record after the axis line counts, null records included, starting at 1 | help *File Formats* |
| Triangle record | `tri, v1, v2, v3, n1, n2, n3` | help *File Formats* |
| Neighbours | n1 opposite v3, n2 opposite v1, n3 opposite v2, 0 = none | help *File Formats* |
| Object / trisolation lines | `OBJECT, 1,` then `TRISOLATION, 1, neighbours=yes,...` | help *File Formats* |

## Surfaces

| Rule | Value | Source |
|---|---|---|
| Create DTM | Delaunay triangulation in plan; string segments used as breaklines (edges forced in); crossing breaklines are skipped | function *Create DTM from layer*; breakline default on is estimated |
| Boundary string | clockwise segments keep triangles inside, anticlockwise ones cut holes | messages `00315_TIP_3`, `01318_TIP_002` |
| Volume to elevation | exact: each triangle is clipped by the plane, prisms integrated | own calculation (equivalent maths) |
| Cut and fill | cut = design below original, fill = design above, sampled on a grid (spacing default = extent / 300) | report wording `APP_CUTFILL_VOL`; grid method and spacing estimated |
| Surface area / plan area | sum of 3D / plan triangle areas | message `APP_OBJECT_REPORT_SURF_AR` |
| Solid volume | divergence theorem over closed triangles | message `APP_OBJECT_REPORT_VOLUME` |
| Contours | intersection of every triangle with each level, chained into strings; D1 = elevation | function *Contour DTM*; string numbering per level estimated |

## Measuring

| Rule | Value | Source |
|---|---|---|
| Segment area sign | clockwise = positive, anticlockwise = negative | messages `00246_TIP_0`, `00286_TIP_5` |
| Reported lengths | 2D length, 3D length and area per segment, with totals | message `00274_TIP_0` |
| Number format in reports | 3 decimals (`############.###`) | message `APP_CUTFILL_VOL` |
| Bearings | clockwise from north, shown as DDD.MMSS | message `APP_ANGLE_IN_DEG` |
| Gradient | percent and degrees | `APP_SEGLENGTHINFO` reports a gradient; units estimated |

## Display

| Rule | Value | Source |
|---|---|---|
| Value colour ramp | blue, cyan, green, yellow, orange, red, magenta, purple | `0x1404d8b60` (ramp list; "red" at `0x142be1f3c`) |
| Background | black by default ("background colour" = black, "graphics text" = white); white optional | default settings table `0x141266780` |
| Graphics cursor | crosshair over the graphics; options: full-screen crosshair, arrow | `0x141266780`: "graphics cursor" = crosshair |
| Pointer cursor | arrow outside the graphics | `0x141266780`: "pointer cursor" = arrow |
| Busy cursor | hourglass while creating DTMs, contours, volumes | `0x141266780`: "busy cursor" = hourglass |
| Mouse buttons | left drag Orbit, right drag Dolly (pan), middle drag Zoom, wheel "Zoom - Follow Mouse" | `0x141266780`: graphics.mouse-left/right/middle/wheel (middle value "Zoom" at `0x142d75150`) |
| Selection colours | active magenta (r=1 g=0 b=1), inactive cyan | `0x141266780`: selection.active.colour, selection.inactive.colour (`0x142d752a0`) |
| Rubber-band colour | white (black on a white background) | `0x141266780`: "rubberband colour" = white |
| Axes colours | X red, Y green, Z blue, bottom left | `0x141266780`: viewer axes x/y/z colour, location bottom_left |
| String colours | 15-colour palette by string number | estimated (comes from a styles file not shipped) |
| DTM face colour | shaded gold (214,148,52) or elevation ramp | help image *SplitScreen.png*; exact value estimated |
| Coordinates order on screen | Y, X, Z (Y green, X red, Z blue) | help image *interface_900x691.png* status bar |
| Window layout | menus, toolbar, Navigator, Preview, Properties, Layers, Graphics, message window with function chooser, status bar, Planes tab | help *The Surpac Interface* |
| Start-up messages | "Drawing commencing - Please wait" | message `APP_DRAWING_NOW` |

## Digitising

| Rule | Value | Source |
|---|---|---|
| New point | each click appends a point to the end of the digitiser string's current segment | help *New point* (digitiserDigitise.htm) |
| Carrying on | without "Start new segment", digitising continues from the last segment of the digitiser string in the active layer | help *Reactivate segment* (digitiserSelectSegment.htm) |
| Start new segment | next point begins a new segment; message "Started new segment for string N" | help digitiserEndSegment.htm; message APP_DIG_NEW_SEGMENT |
| Start next string | string number + 1; "Digitiser string number is now N" | help digitiserNextString.htm; APP_DIG_NEW_STRING_IS |
| Start new string | Digitiser string attributes form: String, Z (only for a horizontal plane), Desc, Use Desc of selected point / User entered Desc, Project selections to the current plane | help digitiserNewString.htm |
| Close current segment | first point added at the end; "Close segment for string N", else "Could not close the segment - insufficient points in segment" | help digitiserCloseSegment.htm; APP_DIG_CLOSED_SEGMENT, APP_DIG_COULDNOT_CLOSE_SEGMENT |
| Delete last point | removes the newest point of the current segment | help digitiserDeleteLastPoint.htm |
| New midpoint | two selected points, a point added halfway | help digitiserMidpoint.htm |
| By following a segment | points from a start to an end point of one segment are copied, not projected | help digitiserFollowSegment.htm |
| Reactivate segment | a chosen segment of the active layer becomes current; a circle marks its last point | help digitiserSelectSegment.htm |
| Snap | off by default; snap to point or to line (Z interpolated) | setting "snap mode" = off in `0x141266780` (`0x142d731cc`); help *New point* |
| Prompt | "Digitise a point using the mouse" | message APP_DIG_DIGITISE_POINT |
| Point message | `y=…,x=…,z=…` / `desc=…` when "message for each point" is on | message APP_DIG_DUMP_POINT |
| Esc / Enter | Esc leaves the digitiser; Enter = Start new segment | estimated |

## DTM cut and fill with a boundary (checked against the original's report)

Report used: demo_data/demo update/2026_11_25_update_topo_progres_tofu_sma_vol_.pdf (first DTM =
earlier survey, second DTM = later survey, boundary string 1 with 12 segments, density 1.000).

| Rule | Value |
|---|---|
| Per segment | each closed segment of the boundary string gets its own line, in file order |
| Cut | second DTM below the first: volume and plan area |
| Fill | second DTM above the first |
| Nett vol | fill − cut; nett tonnage = nett vol × density |
| Common area | where both surfaces are at the same height (within 0.5 mm; best match to the report, estimated) |
| Method | exact: boundary triangulated, both surfaces' triangles overlaid, the difference of the two planes integrated on every piece (split where it is zero); multi-threaded |
| Result file | boundary segments with D1 cut vol, D2 cut area, D3 fill vol, D4 fill area, D5 common area, D6 nett vol on the first point (as `..._vol_.str`) |

Result on the person's data (1.88 M and 1.82 M triangles) in about 0.5 s:
total cut 5,966,449.946 (report 5,966,451.795), fill 26,735.483 (report 26,735.236); every
segment within 0.02 % on cut volume.

## Large data

Binary and text files are read straight into points (≈0.15 s for 1.9 M triangles and 950 k points);
surfaces, and string layers over 100 000 points, are drawn on the graphics card (uploaded once,
redrawn only with the camera); the point under the pointer is looked up only when the pointer or
view moves.

## Drawing styles (.ssi) and string types

From the program's default styles file (C:\Users\Public\GEOVIA\Surpac\662_x64\share\styles\styles.ssi)
and the demo data's style files (marker.ssi, red_dtm.ssi, geology.ssi ...):

| Rule | Value |
|---|---|
| Which file | the string file header names it (4th field, e.g. `pit,28-Aug-01,,red_dtm.ssi`); `SSI_STYLES:` = the program's styles folder; plain names beside the data file or in the working folder; Display menu can force one file for all layers |
| Sections | `STRINGS:` (string numbers) and `TRIOBJECTS:` (DTM object numbers, face colour) |
| Keys | `default`, a number, or a range `from, to, step` (`10, 99, 10` = 10, 20 ... 90) |
| Type of a string (`ssi_method`) | none/`line` = line; `marker` = points; `polygon` = filled closed area with its outline; `arrow` = line with direction arrows; `d1`, `z`, `x`, `y`, `#string-segment-no` = text labels; combined with `|` (e.g. `marker|d1`, `line|z/200/5`) |
| Colour | `HGS_color=lines=text=edges=markers=<name or r= g= b=>`; faces `HGS_color=faces=(diffuse=..., transmission=...)` (transmission other than black = see-through) |
| Line | `HGS_line_pattern` (`|--->` solid, `(...)` dotted, `|- ->` dashed, `(-.-)` dash-dot, `|-..->`/`(phantom]` dash-dot-dot, `[---]` dashed edge), `HGS_line_weight` |
| Points | `HGS_marker_symbol` (`+ x * . () @ (.) /\ /.\ [] [*] <>`), `HGS_marker_size` (0.5 = normal) |
| Default numbers | default yellow line; 1 white, 2 blue, 3 r0 g.6 b.8, 4 r.478 g.819 b.478, 5 r.349 g1 b.349, 6 yellow, 7 r1 g.6 b.2, 8 red, 9 r1 g.4 b1; 10-99 repeat by last digit (x0 white ... x8 like 9); 30000 grey arrow line, 30001 dotted brown, 30002 cyan polygon, 30003 marker, 30005 contour line with Z, 30006 string-segment numbers, 30007 D1 text, 30008 marker with Z; DTM object 1 gold, 2 blue ... default light green |
| Estimated | exact pixel size of markers, dash lengths, colour names not in the file (HOOPS names are approximated) |

## Binary string and DTM files

Worked out from the demo data's binary files (tutorials/pit_design/weathering_contact, solids/*):
string file = header and axis as text, 5 zero bytes, then records [string i32][y f64][x f64][z f64]
[description NUL-terminated], big-endian; string 0 ends a segment, string 0 with "END" ends the file.
DTM = header line, the same point records to END, then tagged records 1 OBJECT [i32][text],
2 TRISOLATION [i32][text], 3 triangle [i32 number, v1, v2, v3, n1, n2, n3][text], -1 end.
All 490 demo .str/.dtm files open (one DTM's string file is missing from the folder).

## Edit functions (Edit toolbar)

Order and grouping from the person's picture (attachments/picture-4.png), matched one by one to
the help's icon table (gui/oldIconsNewIcons.htm, toolbar "Edit"). Rules from the help pages
(graphics/proxyEdit.htm, strnum, strcopy, segcopy, edseg, ptins, edpoint, gsmooth, expseg, clear,
string/stringRenRange, basicConcepts/ranges):

| Function (chooser name) | Rule |
|---|---|
| All | keeps running until cancelled (Esc); only the active layer can be edited ("The point selected is not in the working layer and cannot be edited") |
| POINT / SEGMENT / STRING MOVE | select and drag; feedback while dragging; Z unchanged in plan |
| SEGMENT / STRING MOVE ROTATE | digitise the pivot point, then drag the item about it; reports the angle in DDD.MMSS |
| POINT / SEGMENT / STRING DELETE | select to delete |
| STRING DELETE RANGE | range specifier form; active layer only |
| DELETE LAYER / DELETE ALL LAYERS | Edit > Layer > Close / Close all; confirmation when data was modified |
| POINT INSERT | select the point after which to insert, then drag; Enter/Edit a point form (Y, X, Z, Descriptions) |
| SEGMENT / STRING COPY (and COPY ROTATE) | drag to the new position (or rotate about a pivot); form asks the string number of the copy |
| SEGMENT / STRING RENUMBER | select; form "to string" |
| STRING RENUMBER RANGE | from range -> to range, one-to-one (1,5 -> 10,50,10) or many-to-one (1,5 -> 10); missing strings are ignored |
| Range syntax | `7`, `1,8`, `1,10,2`, `150,120,-10`, parts joined with `;` |
| POINT / SEGMENT / STRING / LAYER MATHS | field (X, Y, Z, D1…) = expression with X, Y, Z, D1… and + - * / ^ ( ) |
| SEGMENT / STRING REVERSE | select to reverse the direction |
| GRAPHICAL SEGMENT BREAK (toolbar) | function `0x1401168d0`: select any line of a segment ("Select the segment to break"); that line is removed. Open segment -> two segments; closed segment -> opened at that line, one segment starting after it. "Cannot break a segment after the last point on a segment" (APP_CANT_BREAK2); "The selected line segment is invalid or not found." |
| GRAPHICAL SEGMENT JOIN (toolbar) | function `0x14010b340`: select the first and second segment anywhere along them; the first is reversed if the pick is nearer its start, the second if the pick is nearer its end, so the picked ends meet; the second's points are added to the first and the second is removed. Checks in order: APP_NOT_SAME_STRING, APP_SAME_SEGMENT, APP_NOT_IN_WORKSWA, APP_STR_CLOSED |
| SEGMENT CLOSE | open segment only ("The selected segment is already closed") |
| SMOOTH STRINGS | string range; cubic curve through the points, original points kept; spline method drops lines < 0.01 |
| EXPAND SEGMENT | by distance (outward, negative contracts) or percentage of area (closed only); the new segment is added (Add mode) |
| POINT EDIT | select; Enter/Edit a point form |
| CREATE POINT | Y, X, Z, Descriptions; appended to the digitiser string |

Estimated: smoothing curve type (Catmull-Rom), expand corner handling (mitred, limited to 4x),
maths operators beyond + - * /.

## Navigator

A folder tree starting from every drive (and SSI_ folder aliases when set), opened down to the
working directory; double-clicking a folder makes it the working directory, double-clicking a
file opens it in a new layer. Layout from the person's screenshot (attachments/picture-3.png).

## Toolbars

Laid out after the person's screenshot of the running original (attachments/picture-1.png): rows of
icon groups with dotted grips – file/undo, zoom/orbit/pan, view directions, select, digitise and
point editing, DTM faces/edges/colour/lighting, inquire; string editing, "Z scale" (vertical
exaggeration) and "Transp." (DTM transparency) sliders, surfaces; point labels (+12, X, Y, Z, D1),
grid, background, cursor, layers. Icons are newly drawn, not copied. Exact icon order is estimated.

## Interaction (own choices, estimated)

Wheel zoom factor 1.0015 per scroll unit, pick radius 9 px, 3D start view azimuth −30° / elevation 35°,
undo depth 40 per layer.
