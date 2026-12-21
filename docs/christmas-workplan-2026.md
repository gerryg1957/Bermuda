# Christmas workplan 2026
Bermuda and Bermuda Quality Index (BQI) | 21 December 2026

## 1. Where we have reached

Bermuda has become an integrated environment for studying Go, combining professional games, personal games, pattern searches and engine-assisted analysis. The latest development work is committed and pushed, as confirmed by the user.

| Component | Status |
|---|---|
| Professional database and indexing | Established |
| Pattern and joseki searches | Established |
| My Games and saved studies | Operational |
| Long-running tasks, pause and resume | Completed |
| Whole-game KataGo analysis | Completed |
| Saved analysis and provenance | Operational |
| Interactive candidate exploration | Operational |
| Unified three-column study workspace | Completed |
| KDE launcher and KataGo configuration | Verified |
| Personal playing strengths and weaknesses | Under development |
| Windows compatibility | Outstanding |
| Play against KataGo | Future development |

Installation housekeeping is complete: the old Flatpak and redundant named debug executables were removed, KDE launches the release build, and Bermuda selects the intended ROCm engine, network and configuration without launcher overrides. Old Flatpak application data was retained.

## 2. Bermuda development

### A. Consolidation and usability

High priority; relatively little work anticipated. Spend time using the application before introducing substantial new functionality.

- [ ] Resolve the remaining minor cosmetic issue in the study workspace.
- [ ] Review SGF comments and engine-generated information.
- [ ] Check consistency between Professional Games, My Games and Saved Studies.
- [ ] Test normal study workflows for unexpected navigation or state changes.
- [ ] Check recovery of saved analysis after restarting Bermuda.
- [ ] Avoid adding controls unless they serve a clearly identified purpose.

An important usability test is whether the user always knows what they are doing and why.

### B. Performance and reliability

Observed on 21 December: 160–200 positions/minute, 97% GPU utilisation during analysis and approximately 10% when idle. A 250-position game at 160/minute takes approximately 94 seconds. Saved candidate moves appear immediately when navigating analysed positions. These are observations, not controlled benchmark results; earlier ROCm usage and the reason for throughput variation remain unverified.

- [ ] Establish a reproducible benchmark using previously unanalysed games.
- [ ] Investigate variation in analysis rate.
- [ ] Establish the relationship between visits, accuracy and throughput.
- [ ] Check that analysis storage grows at a manageable rate.
- [ ] Test recovery from interrupted analysis and application shutdown.

There is no immediate need to optimise performance.

### C. Personal playing strengths and weaknesses

The principal unfinished development item in the original workplan. Move beyond individual mistakes towards recurring characteristics of someone's play.

- [ ] Identify recurring types of significant mistakes across personal games.
- [ ] Distinguish isolated mistakes from repeated weaknesses.
- [ ] Recognise recurring strengths as well as weaknesses.
- [ ] Connect weaknesses with relevant professional game searches.
- [ ] Develop a useful graphical presentation rather than another lengthy report.
- [ ] Investigate how BQI findings might inform personal game assessment.

Do not rush into defining a scoring system before BQI provides evidence.

### D. Next-move quiz

Present a professional game position and invite the player to choose the next move. Potential scoring approaches include comparison with the actual move, KataGo's preferred moves and estimated move cost. Matching the professional's move should not necessarily be the only way to obtain full marks.

### E. Packaging and distribution

- [ ] Produce an updated openSUSE Tumbleweed package.
- [ ] Produce an updated Flatpak package.
- [ ] Test installation and startup on Windows 11.
- [ ] Investigate the outstanding Windows startup and memory problem when further evidence is available.
- [ ] Check packaged installations use the correct application data locations.

Packaging tests should not compromise the operational development installation.

### F. Play against KataGo

Retain in the longer-term workplan; not a Christmas priority.

## 3. Bermuda Quality Index (BQI)

A separate research project, not a Bermuda development branch. Investigate whether playing quality can be characterised objectively using engine analysis, and whether characteristics vary with strength and historical period. The eventual output should be a small reference dataset and established findings that Bermuda can use.

### Where we have reached

| Dataset | Size |
|---|---:|
| Professional database (last audit) | 169,397 |
| 2022–2025 professional cohort before exclusions | 24,613 |
| Initial professional sample | 200+ |
| Initial amateur sample | 200+ |

The professional corpus, ROCm engine and supporting Bermuda infrastructure make the initial experiment computationally feasible.

### A. Establish the research dataset

- [ ] Confirm the current professional dataset and exclusions.
- [ ] Select a representative sample of recent professional games.
- [ ] Acquire suitable amateur games from OGS.
- [ ] Initially concentrate on games between two players of approximately 5-kyu strength.
- [ ] Exclude handicap games and non-19×19 games from the initial comparison.
- [ ] Check komi, rules, game completeness and duplicate identities.
- [ ] Record selection criteria for reproducibility.

### B. Establish confidence in engine measurements

To distinguish moves costing one point from moves costing two points, establish how reliably KataGo can make that distinction at the chosen analysis depth.

- [ ] Analyse identical positions at different visit budgets.
- [ ] Measure stability of estimated move costs.
- [ ] Investigate whether deeper analysis changes mistake classifications.
- [ ] Ensure symmetrical or effectively equivalent moves are treated fairly.
- [ ] Check effects of forced moves, passes, resignations and already decided games.
- [ ] Select a defensible analysis configuration for the main experiment.

### C. Investigate what distinguishes professionals from amateurs

Test, rather than assume, the hypothesis that frequency and severity of costly moves differ substantially between professional and amateur games.

| Potential measurement | Question |
|---|---|
| Average move cost | How much does a player concede per move? |
| Median move cost | What does a typical move cost? |
| Moves costing over 1 point | Frequency of relatively small mistakes? |
| Moves costing over 2 points | Frequency of more substantial mistakes? |
| Moves costing over 5 points | Frequency of serious mistakes? |
| Moves costing over 10 points | Frequency of major errors? |
| Worst moves | How severe are the largest mistakes? |
| Distribution of move costs | What is the overall pattern of play? |
| Game stage | Where do quality differences emerge? |
| Consistency | How much does quality vary between games? |

These are candidate measurements, not an agreed definition of the Quality Index. A distribution of characteristics may be more informative than a single number.

### D. Computational requirements

At 160 positions/minute, 400 games averaging 250 positions represent 100,000 positions and approximately 10 hours 25 minutes of processing. At 200 positions/minute, the estimate is 8 hours 20 minutes. These estimates exclude overhead, interruptions and repeated analysis at different visit budgets. A carefully selected sample is sufficient initially; there is no need to analyse the entire professional database.

### E. Historical playing quality

Retain the original historical research ambition: before Shin Fuseki, after Shin Fuseki, the modern professional era (particularly from around 1970), post-AlphaGo, and recent professional play (particularly 2022–2025).

First establish whether measurements distinguish contemporary players of different strengths. Historical comparisons raise additional questions about komi, rules, playing styles, completeness and the appropriateness of modern engine evaluations.

### F. Reconsider the Chamber of Horrors

BQI may enable examples of mistakes characteristic of particular playing strengths. Test whether a professional's Chamber of Horrors looks substantially different from that of a 5-kyu player. Old HTML and PDF reports are not commitments to future development; retain useful ideas without necessarily preserving their presentation.

## 4. Relationship between the projects

Bermuda and BQI share the game corpus, KataGo and canonical game identity. Bermuda focuses on study, personal games and learning tools; BQI focuses on controlled experiments, playing-quality research and reference datasets. Validated findings and a small reference dataset may eventually flow into Bermuda.

Keep Bermuda stable and usable while BQI remains free to experiment. Avoid embedding speculative research assumptions in Bermuda, and reuse existing infrastructure where practical.

## 5. Suggested Christmas priorities

| Order | Task | Intended outcome |
|---|---|---|
| 1 | Use Bermuda for ordinary study | Identify genuine usability issues |
| 2 | BQI analysis-depth experiments | Confidence in measurements |
| 3 | Prepare professional and amateur samples | Reproducible dataset |
| 4 | Run initial BQI comparison | First substantive findings |
| 5 | Bermuda packaging and testing | Updated distributable versions |
| 6 | Review personal-game development | Informed by experience and BQI |
| 7 | Next-move quiz | Additional learning facility |

This is a proposed order, not a fixed timetable.

## 6. What success would look like by the end of Christmas

- A stable Bermuda version suitable for everyday Go study.
- Updated distributable Linux packages and progress on Windows testing.
- A reproducible BQI experiment comparing professional and amateur play.
- Evidence about which measurements genuinely distinguish playing strengths.
- A clearer direction for Bermuda's personal-game learning facilities.

**The most important change is that we can now spend more time investigating Go and less time building the tools with which to investigate it.**
