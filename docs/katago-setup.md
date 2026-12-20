# Set up optional KataGo analysis

Open **Help → Set up KataGo**, or **Set up KataGo** in the Analyse → KataGo panel.
Bermuda's database and study features work without KataGo.

## Guided installation

Choose **Guided setup**, then choose whether to keep the computer
responsive (recommended) or allow analysis to use more CPU. Select **Install and
set up**. No installation directory or file paths are required.

Bermuda detects 64-bit Intel/AMD Linux or Windows and whether AVX2/FMA instructions
are available. It downloads the appropriate official KataGo 1.18.1 CPU package
and the official b10c384h6nbttflrs network published with KataGo 1.17.0. Both are
pinned to their published SHA-256 digests. Download size is about 80 MB on Linux
and 44 MB on Windows. Allow 300 MB of disk space.

Files are kept below Bermuda's per-user data directory, in `katago/managed`.
On Linux this normally means `~/.local/share/bermuda/katago/managed`; an
`XDG_DATA_HOME` override is honoured. Paths on other platforms are selected by
the operating system's per-user application-data convention.

Bermuda extracts the Linux AppImage so FUSE is not required, creates an analysis
configuration, and automatically runs a short test. Only successful analysis
activates and saves the new setup. Choose **Done** when it reports ready.
No administrator privileges, compiler or graphics runtime is needed for this
CPU route. The Linux binary still requires a compatible system; failures are
reported without replacing an existing setup.

Partial downloads are removed after failure or cancellation. Verified complete
installations are retained, including when their analysis test fails, so the test
can be retried while the dialog remains open. Closing the dialog before success
leaves the previously saved setup unchanged. The installer does not remove an
older engine or overwrite an existing custom configuration.

The responsive profile uses one simultaneous position, with at most two search
workers and two Eigen evaluation workers. The faster profile permits up to six
of each, adjusted down for machines reporting fewer processors. These are worker
limits, not a fixed percentage of CPU use. They are conservative starting points,
not a benchmark-derived optimum.

## Use an existing or custom installation

Choose **Advanced: my own installation**. Browse to the engine and a compatible network.
Under **Advanced: analysis configuration**, choose a tuned analysis configuration,
or leave blank for Bermuda's starting configuration. Run **Test setup**, then
**Save**. This route also supports graphics-accelerated engines once their runtime
requirements are installed. Custom networks are not replaced automatically.

Existing `BERMUDA_KATAGO_EXECUTABLE`, `BERMUDA_KATAGO_MODEL` and
`BERMUDA_KATAGO_CONFIG` environment overrides remain authoritative and are shown
read-only. Guided installation is disabled while these overrides are present;
remove them from the launch environment and restart to use managed installation.

Automatic installation currently supports x86-64 Linux and Windows. Other
platforms use the custom-installation route. The read-only hardware check lists visible Linux graphics devices; it does not
validate GPU compute runtimes or install drivers.

### Tested native AMD ROCm route

On 8 December 2026, a source-built KataGo 1.18.1 ROCm engine on an RX 9070 XT
passed numerical checks and whole-game desktop testing on openSUSE Tumbleweed.
See [the build and acceptance record](katago-rocm-rx9070xt.md) for the packages,
compiler paths, comparison results and reversible local setup. This is an
Advanced/native route; guided installation still provides CPU analysis.

## Use a remote engine

Choose **Remote engine** when KataGo runs on another computer: a desktop with a
good graphics card, a server reached over SSH, or a cloud GPU. A remote engine
is a program on this computer that Bermuda starts as if it were KataGo, and
that passes Bermuda's analysis requests to the real engine and its answers
back. For example, a script that runs KataGo over SSH:

    #!/bin/sh
    exec ssh gpu-box katago "$@" -model b18.bin.gz -config analysis.cfg

or `katago-remote`, a forwarder for KataGo on a cloud GPU (Linux only for now).
Windows includes an SSH client, so the same approach can work there.

Browse to the program and give the engine a name, such as "b18 on the desktop".
The network and analysis configuration are chosen where KataGo runs, so Bermuda
doesn't ask for them. Bermuda starts the program with
`analysis -override-config reportAnalysisWinratesAs=BLACK`; it must pass these
arguments on to KataGo (the `"$@"` above, which also supplies the `analysis`
command), so that results are from Black's point of view.

Run **Test setup**, then **Save**. The test reports the KataGo version, and the
network if the engine reports it. The name you choose is a label.
Bermuda can resume saved work or deepen candidates when the reported
KataGo version, network hash and analysis configuration hash all match.
Engines without these details still work. Each analysis starts fresh, so
restarting can repeat paid work. You can still review earlier results.
See [remote analysis identity](katago-integration.md#what-identifies-remote-analysis).

Starting a remote engine can take a while, for example while a cloud GPU starts.
A remote engine's program and name are saved separately from your own
installation, so switching between them keeps both. The `BERMUDA_KATAGO_*`
environment overrides apply to your own installation only. Some remote engines serve
one analysis at a time, as Bermuda does: don't use the same one from two
programs at once.

## Flatpak and custom engines

For the Flatpak edition, **Install for me** is the tested CPU route. Bermuda
installs its engine, network and configuration inside its own application data.

**Advanced: my own installation** remains available, including custom networks.
Select files through the file chooser and run **Test setup**. The engine runs
inside Flatpak: a KataGo executable that works in a host terminal may depend on
libraries or GPU runtimes that are not available there. Access to the executable
alone does not supply those dependencies. Custom GPU engines have not yet been
validated for Bermuda's Flatpak package.

Remote engines are not supported from the Flatpak edition yet. The program runs
inside the sandbox, where it cannot reach the host's SSH configuration and keys
or other tools it may need. Use the native RPM or source build for a remote
engine.

If an existing tuned engine cannot run in Flatpak, use the native RPM or source
build for now. Do not replace a working engine merely to change package format.
The RPM and Flatpak use separate settings and managed data locations.

## What the test means

The test analyses an empty 19×19 board with Black to play, Japanese rules, komi
6.5 and a 10-visit budget. It reports a candidate, evaluation and elapsed time
including startup. This confirms communication and model compatibility; it is
not a speed benchmark or playing-strength measurement. On success it also shows
the KataGo version the engine reports, and for a remote engine, its network.
While a test or an analysis waits for the engine to start, Bermuda shows the
engine's latest message and the time waited, for example while a remote
engine connects or a GPU engine tunes itself on first use.

## Release validation

The pinned Linux AVX2 package and network have completed a real analysis using
the conservative configuration. The integrated Qt wizard must also be checked
in a fresh profile, including restart and subsequent analysis of a loaded game.
Windows packages and other CPU variants require platform testing before claiming
those release packages are validated.

## Returning to setup or changing hardware

The dialog always opens in Guided setup, including after a managed installation.
With a saved network it shows the network name, Test saved setup, Test performance,
Check hardware, and Help me replace my CPU setup. Replacement CPU installation
is explicit and still requires a successful analysis before saving. Advanced
remains available for custom engines, networks and configurations.

Check hardware can be repeated after adding or replacing a card. On Linux it
reads the visible DRM devices and local PCI names, where available, and reports
VRAM if exposed by the driver. Missing inventory is not proof of missing hardware.
CPU instruction checks and visible graphics devices are not performance tests.
Flatpak may expose devices without the compute libraries needed to use them.
Other platforms currently report CPU capabilities only.

Test performance tests the saved selection in Guided mode and the selected files
in Advanced. It pauses Bermuda's other analysis engines, starts an independent
setup engine, performs an untimed 10-visit warm-up, then analyses three fixed
synthetic 19x19 positions with up to 100 visits each (Black to play, Japanese
rules, komi 6.5). It reports actual completed visits, elapsed seconds per position,
and total visits divided by total measured time. Engine startup is excluded;
request/response and GUI scheduling overhead are included. Each position has a
five-minute timeout and Stop test is available. Closing cancels the run. The
study board and saved setup are not changed by the test.

This small sample is useful for repeated comparisons using the same network,
configuration and an otherwise idle computer. It does not establish playing
strength or rank different networks by quality. Other engine limits in a custom
configuration may stop a sample before 100 visits; the report uses actual visits.

Automatic GPU packages and Conservative / Suggested / Give it a try network
recommendations remain pending. They require a verified engine/runtime route and
a curated compatible model set; the CPU installation choices currently change
worker counts with the same network. No GPU or network optimum is claimed.

### Selecting an AppImage manually on Linux

Manual setup recognises AppImages by their file header, even when named simply
`katago`. Choose **Prepare AppImage…** to copy and extract the selected engine
into Bermuda's own data directory. This runs the selected executable: use a
trusted KataGo download. Unlike guided installation, custom files are not
verified against Bermuda's pinned download hashes.

The original file, model and configuration are unchanged. After preparation,
the executable field points to the extracted `AppRun`. Choose **Test setup**,
then **Save** after a successful test. Extraction runs in the background and
can be cancelled; failed preparations remove their temporary copies. Completed
copies remain available even if the subsequent analysis test fails.

This avoids AppImage FUSE mounting inside Flatpak. It does not install missing
GPU drivers or make every host executable compatible with the Flatpak runtime.
Already extracted installations can still be selected directly; their entire
supporting folder must remain accessible, not only the `AppRun` file.
