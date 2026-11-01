# Etcharion — English

app-title = Etcharion
app-subtitle = Open-source CAM/DFM workstation for PCB fabrication
status-ready = Ready
status-no-board = No board open

menu-file = File
menu-edit = Edit
menu-preferences = Preferences…
prefs-title = Preferences
prefs-appearance = Appearance
prefs-theme = Theme
prefs-density = Density
prefs-toolbar = Toolbar
prefs-view = View
prefs-selection-width = Selection frame
prefs-selection-width-hint = Stroke width in screen pixels
prefs-input = Input
prefs-performance = Performance
theme-dark = Dark
theme-midnight = Midnight
theme-light = Light
density-compact = Compact
help-preferences = Preferences
menu-origins = Origins
origin-space = Space origin
origin-grid = Grid origin
origin-film-box = Film box origin
origin-panel-array = Panel array origin
origin-datum = Datum origin…
origin-reset = Reset origins
datum-hint = The picked point receives these coordinates.
datum-pick = Use cursor
datum-apply = Apply
menu-view = View
menu-tools = Tools
menu-help = Help

action-open = Open…
action-new-project = New project
action-import = Import…
import-title = Import
browser-up = Up
browser-parent = Parent folder
import-format = Import type
import-use-path = Use path
import-use-folder = Use this folder
import-selected = Selected
import-sources = File or folder
import-auto = Automatic
import-gerber = Gerber X2
import-odb = ODB++
import-ipc = IPC-2581
import-pads = PADS ASCII
import-ncdrill = NC Drill (Excellon)
import-ncmill = NC Mill (Excellon)
import-dxf = DXF
import-queued = Queued for a later stage
import-run = Import
cancel = Cancel
import-hint = Choose a file or a folder. Automatic detection covers Gerber, ODB++, IPC-2581 and Excellon.
action-export = Export…
action-print = Print…
status-new-project = New project
status-planned = In development
action-quit = Quit
action-fit = Fit to board
action-about = About

action-labels = D-code labels
action-save = Save project
open-title = Open board
open-path = Path
open-recent = Recent
open-empty = No recent files
action-save-as = Save as…
save-title = Save project
action-confirm = Choose
action-tables = Tables
action-theme = Next theme
tab-layers = Layers
tab-apertures = Apertures
status-saved = Saved

action-undo = Undo
action-redo = Redo
action-rotate = Rotate 90°
action-mirror-x = Mirror X
action-mirror-y = Mirror Y
action-delete = Delete
action-find = Find
action-mirror = Mirror
action-move = Move
action-copy = Copy
status-copied = Copied
status-move = Move: drag the selection
status-moving = Moving
status-pending = select objects
status-move-pick = Move: select objects or an area first
status-history = History

action-pour = Pour layer
action-dfm = DFM check

action-stackup = Stackup preview

panel-cursor = Cursor
panel-zoom = Zoom
panel-selection = Selection
panel-object = Object info
panel-inspector = Inspector
panel-nothing = Nothing selected
panel-layer = Layer
panel-kind = Kind
panel-size = Size
panel-table = Table

tab-findings = Findings
status-clean = No findings
panel-run-dfm = Run DFM to see findings

panel-profile = Profile
action-run-dfm = Run DFM
panel-netlist = Netlist
action-extract-netlist = Extract netlist
panel-rule = Rule
panel-measured = Measured
panel-limit = Limit

panel-columns = Columns
panel-rows = Rows
panel-gap = Gap
panel-rail = Rail
panel-fiducial = Fiducial
panel-vscore = V-score
panel-dcode = D-code
action-build-panel = Build panel
panel-instances = Instances

action-collect = Collect from board
panel-empty-library = Library is empty
action-add-sample = Add a 0603 footprint
action-apply = Apply

panel-expansion = Expansion
panel-thickness = Stencil
action-generate-paste = Generate paste

panel-film = Film compensation
panel-offset = Offset
panel-scale = Scale
action-apply-film = Compensate

stackup-copper = copper
action-rebuild = Rebuild from board
stackup-kind = Kind
stackup-name = Name
stackup-thickness = Thickness
stackup-material = Material
action-add-copper = Add copper
action-add-dielectric = Add dielectric
stackup-clean = Stackup is consistent
stackup-issue-thickness = row without thickness
stackup-issue-link = copper row not linked to a copper layer
stackup-issue-duplicate = layer used by two copper rows
stackup-issue-dielectric = dielectric row claims a copper link
stackup-preview = PREVIEW

action-help = Help & shortcuts
action-collapse-left = Toggle left stack
action-collapse-right = Toggle right stack
action-fit-window = Fit window
panel-measure = Measure
palette-hint = Type a command…
palette-footer = ↑↓ choose · Enter run · Esc close
palette-empty = No matching commands
help-shortcuts = Shortcuts
help-shortcuts-hint = Every key is listed in the shortcut reference:
shortcut-group-file = File
shortcut-group-view = View
shortcut-group-tools = Tools
shortcut-group-edit = Edit
shortcut-group-windows = Windows
camera-hud = Camera HUD
view-vsync = V-Sync
view-vsync-hint = The change takes effect after a restart
zoom-anchor = Zoom anchor
zoom-anchor-cursor = Cursor
zoom-anchor-centre = View centre
zoom-anchor-origin = Space origin
input-profile = Profile
prop-layer = Layer
prop-layer-name = Name
prop-object = Object
prop-negative = Negative (clear)
prop-apply = Apply
layer-kind-copper = Copper
layer-kind-mask = Solder mask
layer-kind-silk = Silkscreen
layer-kind-paste = Paste
layer-kind-drill = Drill
layer-kind-outline = Outline
layer-kind-mechanical = Mechanical
layer-kind-other = Other
layer-side-top = Top
layer-side-bottom = Bottom
layer-side-inner = Inner
layer-side-none = None
input-mouse = Mouse
input-touchpad = Touchpad
help-pointer = Pointer
help-pointer-wheel = Pan the view vertically
help-pointer-wheel-shift = Pan the view horizontally
help-pointer-wheel-ctrl = Zoom at the cursor
help-pointer-box = Box-select objects; the list appears in the inspector
help-pointer-scroll = Pan the view
help-pointer-pinch = Zoom at the cursor
help-pointer-drag = Pan the view
help-cycle = Cycle overlapping objects under the cursor
help-pointer-pan = Pan the view
help-pointer-click = Select one object (right button)
help-pointer-cycle = Click again on the same spot to reach the next overlapping object
help-fit = Fit the free area between panels
help-fit-window = Fit the whole window
help-palette = Command palette
help-open = Open a board or project
help-save = Save the project
help-help = This help
help-undo = Undo
help-redo = Redo
help-delete = Delete the selection
help-find = Focus the filter field
help-move-copy = Move the selection / duplicate in place
help-rotate = Rotate by 90° around the space origin
help-mirror = Mirror across the vertical or horizontal axis through the space origin
help-nudge = Move by 0.1 mm, or 1 mm with Shift
help-widen = Widen or narrow the selected trace
help-measure = Measure between two points
help-labels = D-code labels
help-collapse = Collapse or reopen the left or right stack
help-escape = Close the palette or this window; then clear the selection
help-modes = Modes
mode-cam-desc = layers, objects, pours and film compensation
mode-panelize-desc = array the board and check the panel
mode-analysis-desc = design rules, findings and connectivity
mode-aperture-desc = the aperture library and applying it
mode-component-desc = footprints and placement
mode-stencil-desc = paste derived from copper with release metrics

action-workspaces = Workspaces
panel-workspace-name = Name
action-save-workspace = Save current
action-apply-workspace = Apply
action-delete-workspace = Delete
workspace-empty = No saved workspaces
status-workspace-saved = Workspace saved

action-new-aperture = New aperture
action-new-footprint = New footprint
action-save-recipe = Save recipe
panel-recipe-name = Recipe name
aperture-shape = Shape
shape-circle = Circle
shape-rectangle = Rectangle
shape-obround = Obround
shape-rounded = Rounded rectangle
panel-width = Width
panel-height = Height
panel-diameter = Diameter
panel-radius = Corner radius
action-add-library = Add to library
action-add-pad = Add pad

toolbar-full = Toolbar: full width
toolbar-left = Toolbar: left
toolbar-centred = Toolbar: centred
density-labels = Labels
density-icons = Icons
action-reset-layout = Reset layout
stage-import = Import
stage-dfm = DFM
stage-etch = Etch
stage-panel = Panel
stage-output = Output
panel-units = Units
panel-objects = Objects
panel-history = History

mode-cam = CAM
mode-panelize = Panelize
mode-analysis = Analysis
mode-aperture = Aperture
mode-component = Component
mode-stencil = Stencil
mode-cam-short = CAM
mode-panelize-short = Panel
mode-analysis-short = Rules
mode-aperture-short = Apt
mode-component-short = Part
mode-stencil-short = Paste
panel-dfm-checks = DFM checks

panel-data-layers = Data layers

action-more = More
panel-uses = Uses

panel-empty-cam = Click a pad, trace or region to inspect it
panel-empty-analysis = Run DFM, then pick a finding
panel-empty-stencil = Generate paste to see release metrics

panel-filter = Filter job data…

stub-show-left = Show job data
stub-hide-left = Hide job data
stub-show-right = Show inspector
stub-hide-right = Hide inspector
panel-pads = Pads
panel-min-area = Min area ratio
panel-below-area = Below area
panel-below-aspect = Below aspect
panel-position = Position

job-running-dfm = Running DFM…
job-running-nets = Extracting netlist…

panel-placed = Placed
panel-no-components = No components in the source
panel-library = Library
panel-value = Value
panel-footprint = Footprint
panel-side = Side
panel-rotation = Rotation
panel-pins = Pins

panel-empty-component = Pick a placed component or a library item

panel-snap = Snap
panel-snap-grid = Snap and draw the grid at this step
panel-snap-object = Snap to object vertices and edges

panel-grid = Grid

panel-snap-object-short = Object

panel-aperture = Aperture
panel-tool = Tool
panel-stroke = Stroke
panel-polarity = Polarity
polarity-dark = Dark
polarity-clear = Clear
panel-points = Points
panel-holes = Holes
panel-net = Net
panel-index = Index
panel-selected = Selected
panel-selected-list = Selection
action-clear-selection = Clear selection
snap-vertex = vertex
snap-edge = edge
shape-polygon = Polygon
shape-outline = Outline
shape-macro = Macro
shape-unsupported = Unsupported
object-flash = Pad
object-trace = Trace
object-region = Region
object-arc = Arc

tool-select = Select
tool-pan = Pan
tool-measure = Measure
help-select = Select tool
help-pan = Pan tool

panel-3d-thickness = Thickness
panel-3d-hint = Drag to orbit · scroll to zoom

panel-pin-net = Pin net
action-clear = Clear

panel-origin = Origin
action-set-origin = Set
action-reset-origin = Reset

panel-layers = Layers

about-title = About Etcharion
about-verify = Lit pixels:
status-gpu = GPU
status-selection = Selection
status-measure = Measure
status-objects = Objects
