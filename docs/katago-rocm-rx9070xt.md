# RX 9070 XT: ROCm build and acceptance

Accepted desktop experiment, 8 December 2026. This records Gerry's native
development setup, not a universal GPU recommendation or a Flatpak validation.
No Bermuda application code or generated engine defaults changed for this step.

## Machine and engine

- AMD Radeon RX 9070 XT, HIP target `gfx1201`; Ryzen 7 5700G host CPU.
- openSUSE Tumbleweed snapshot 20261205, kernel `7.3.7-1-default`.
- Distribution ROCm packages from Main Repository (OSS); HIP `7.2.53211`,
  ROCm Clang `22.0.0.rocm`, MIOpen package `7.2.1-3.1`.
- KataGo v1.18.1, Git revision `92ee95c0a4b25fec214da00951ab69e97e207729`.
- Executable: `~/katago-build-rocm/katago`.
- Network: `~/katago-current/kata1-b18c384nbt-s9402410496-d4158172623.bin.gz`.
- Two analysis threads, 32 search threads per analysis thread, batch limit 64.
- ROCm FP16: enabled explicitly for the numerical check; this backend defaults
  to FP16 in this build when the configuration has no ROCm precision override.

`rocminfo` identified the RX 9070 XT as a GPU with target gfx1201. The separate
Ryzen marketing-name entry was a CPU agent. Both `/dev/kfd` and the render node
already granted Gerry read/write ACL access; no group or permission change was
required. Hardware detection alone was followed by actual numerical testing.

## Installation and build

The resolved package transaction added 31 packages, downloading 1.61 GiB and
using 6.92 GiB installed. It proposed no removals or upgrades. Package versions
and compiler paths below describe this snapshot and must be rechecked on other
machines or after a distribution update.

```bash
sudo zypper --no-refresh install --no-recommends \
  hipcc rocm-hip-devel libMIOpen1-devel \
  hipblas-devel rocblas-devel rocminfo

git clone --depth 1 --branch v1.18.1 \
  https://github.com/lightvector/KataGo.git "$HOME/katago-rocm-src"
```

Automatic CMake detection initially selected `/usr/bin/clang++` for HIP and
failed to find device libraries. `hipconfig --full` and the RPM file list showed
the distribution's separate ROCm compiler and bitcode paths. This succeeded:

```bash
cmake --fresh \
  -S "$HOME/katago-rocm-src/cpp" \
  -B "$HOME/katago-build-rocm" \
  -DUSE_BACKEND=ROCM \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_HIP_ARCHITECTURES=gfx1201 \
  -DCMAKE_PREFIX_PATH=/usr \
  -DCMAKE_HIP_COMPILER=/usr/lib64/rocm/llvm/bin/clang++ \
  "-DCMAKE_HIP_FLAGS=--rocm-path=/usr --rocm-device-lib-path=/usr/lib64/rocm/llvm/lib/clang/22/lib/amdgcn/bitcode" &&
cmake --build "$HOME/katago-build-rocm" --parallel 4 &&
"$HOME/katago-build-rocm/katago" version
```

The result reported `Using ROCm backend` and `Compiled with HIP version
7.2.53211`. Repeated deprecation warnings from bundled nlohmann JSON headers
did not prevent the build. `--fresh` resets only the specified ROCm build's
CMake configuration; the original OpenCL source and build remain intact.

## Numerical acceptance

With other analysis stopped:

```bash
mkdir -p "$HOME/katago-benchmarks"
"$HOME/katago-build-rocm/katago" testgpuerror \
  -model "$HOME/katago-current/kata1-b18c384nbt-s9402410496-d4158172623.bin.gz" \
  -config "$HOME/katago-current/analysis-bermuda-storage-test.cfg" \
  -override-config "rocmUseFP16=true,nnMaxBatchSize=64" \
  > "$HOME/katago-benchmarks/rocm-fp16-check.log" 2>&1
```

Exit status was **0**, with **2,247 positions** checked. Batched FP16 versus
unbatched FP32 had maximum win-rate error 0.62884 percentage points and maximum
score-mean error 0.30921 points. The closest reported batched current-config
margin was 0.15 times the test limit. Unbatched FP16 and batched FP32 also passed.
These are numerical consistency checks against this backend's FP32 output,
not an independent CPU reference or a guarantee about every game's evaluation.

## Timing acceptance

Game: TEI versus gerryg, 6 December 2026, 265 moves including three final passes;
266 positions including the empty board. Japanese rules, komi 0.5, 1,000
requested visits per position. The direct runner used the same captured queries
and local model, a new engine process for each mode and no saved-analysis reuse.
The numerical check had already warmed MIOpen's persistent kernel caches.

| Engine and mode | Analysis seconds | Positions/minute | Actual mean visits |
| --- | ---: | ---: | ---: |
| Patched OpenCL, sequential, batch 64 | 512.59 | 31.14 | 1030.01 |
| Patched OpenCL, queued, batch 64 | 370.31 | 43.10 | 1030.58 |
| ROCm, sequential, batch 64 | 169.88 | 93.95 | 1030.52 |
| ROCm, queued, batch 64 | 142.99 | 111.62 | 1030.67 |

All local figures are one run per mode. ROCm startup to the version reply was
2.81/2.90 s, giving launch-to-final times 172.69/145.89 s respectively. Timings
include host I/O and result delivery; they are not isolated GPU kernel timings
or measurements of a first-ever cold MIOpen start. Queued ROCm delivered about
2.59 times the throughput of queued OpenCL.

The comparison runner invocation was:

```bash
python3 "$HOME/Downloads/bermuda-katago-compare.py" \
  "$HOME/Downloads/queries.jsonl" \
  --engine "$HOME/katago-build-rocm/katago" --threads 32 --batch 64
```

Results: `~/katago-benchmarks/comparison-20261208-114356-gpqry40i/`, including
`summary.txt`, `manifest.json`, configuration/query copies, final responses and
per-mode stderr logs. Keep these files and the numerical-check log.

The native Bermuda whole-game trial displayed **109.3 positions/minute**,
versus **40.6** for the accepted OpenCL setup: about **2.69 times** the throughput.
No separate desktop stopwatch time was captured. About 146 seconds for 266
positions is a rate-derived estimate, not an additional timed measurement.

Matt reported 165 s sequential and 128 s queued on an NVIDIA L4 with TensorRT,
using three-run medians, 16 search threads per position and different b18 model
weights (`s9996604416-d4316597426`). This places the local result much closer to
the cloud result, but is not an exact hardware comparison. Backend and numerical
precision changed together locally; these results do not establish Rusticl
alone as the old bottleneck.

## Local promotion and fallback

The supplied `bermuda-accept-rocm.py` helper promotes the already tested setup
after Bermuda is closed. It verifies the ROCm binary/version and accepted
configuration, copies the tested configuration byte for byte to
`~/katago-current/analysis-bermuda-rocm.cfg`, and updates only matching native
Development launcher Exec entries. It preserves other launcher fields, saves
recovery copies under `~/katago-backups/rocm-accepted-*`, and provides a
`--restore` command for that backup. Unrelated or broken desktop shortcuts are
skipped. It does not change the Flatpak launcher or the repository.

The dedicated profile retains the original configuration bytes, including
OpenCL-only options ignored by the ROCm backend. This deliberate exact copy
preserves the configuration hash: Bermuda's existing ROCm test analysis remains
reusable when the profile path changes. The original OpenCL profile remains
independent. Future numerical setting changes should produce a new analysis
identity in the usual way.

The Development launcher selects these paths through environment overrides:

```text
BERMUDA_KATAGO_EXECUTABLE=/home/gerry/katago-build-rocm/katago
BERMUDA_KATAGO_MODEL=/home/gerry/katago-current/kata1-b18c384nbt-s9402410496-d4158172623.bin.gz
BERMUDA_KATAGO_CONFIG=/home/gerry/katago-current/analysis-bermuda-rocm.cfg
```

These fields therefore remain read-only in Set up KataGo. After promotion,
launch Bermuda Development from the menu and check the engine path there; no
further benchmark is needed merely to confirm a launcher path change.

Keep the fallback files: `~/katago-build-storage-test/katago`,
`~/katago-current/analysis-bermuda-storage-test.cfg`, and
`~/katago-current/tuning/katago-storage-patched-tuning.txt`. The restore command
restores the backed-up launcher entries; it leaves the ROCm installation/profile
available for further experiments and retains all saved analyses. No RPMs,
source/build directories, tuning caches or unrelated old software are removed.

Remaining optional investigation: repeated timings, ROCm thread/batch tuning,
and independent backend-reference checks when diagnosing numerical concerns.
Do not infer a general card ranking from the present single-machine results.

## 16 December 2026: ROCm 7.14.1 rebuild accepted

After the Tumbleweed update, the original executable loaded MIOpen but
reported missing symbol-version information. Rebuilding the same KataGo
revision with HIP 7.14.60850 and LLVM 23 removed that loader warning.
For this package set use `miopen-devel` for `miopen/miopen.h` and a fresh
CMake cache. The device libraries moved to
`/usr/lib64/rocm/llvm/lib/clang/23/lib/amdgcn/bitcode`.

Both executables used the **updated runtime**. We alternated build order
over three runs per build and mode, replaying the same 266 positions at
1,000 requested visits with the network and thread settings above.
Results are median positions/minute (minimum–maximum).

| Mode | HIP 7.2 build | HIP 7.14 build |
| --- | ---: | ---: |
| Sequential | 95.81 (94.75–97.28) | 95.55 (93.32–97.14) |
| Queued | 110.11 (108.94–113.56) | 112.57 (99.72–113.34) |

All six rebuilt runs completed with ROCm reporting `useFP16 = true`.
The ranges overlap; the results show no clear speed gain from rebuilding
and do not isolate the effect of the runtime update. We adopted the rebuild
for compatibility. The original binary was backed up under
`~/katago-backups/rocm-7.2-*/` before replacing the executable in place.
A whole game in Bermuda ran at approximately 110 positions/minute.

Low-priority follow-up: all six rebuilt runs reported an unreadable
`/usr/share/miopen/db/gfx1201_32.HIP.fdb.txt` and a missing
`libMIOpenCKGroupedConv_gfx1201.so`. Check package availability if revisiting
performance. Neither warning explains the slower queued run on its own.

## Upstream references

- [KataGo v1.18.1 build instructions](https://github.com/lightvector/KataGo/blob/v1.18.1/Compiling.md)
- [Pinned numerical-test implementation](https://github.com/lightvector/KataGo/blob/92ee95c0a4b25fec214da00951ab69e97e207729/cpp/command/gputest.cpp)
- [Clang HIP dependency paths](https://clang.llvm.org/docs/HIPSupport.html)
- [CMake fresh configuration](https://cmake.org/cmake/help/latest/manual/cmake.1.html#cmdoption-cmake-fresh)
