# Move map (experimental)

Open My games → Report card → Move map.

Each dot represents an assessed personal move from the latest saved whole-game
analysis. The horizontal axis is Euclidean distance in grid spacings from the
played move to [KataGo’s saved recommendation](whole-game-analysis.md#candidate-ordering). The vertical axis is the estimated
point loss between the consecutive saved positions, signed for the player who moved.
Negative estimates are plotted at zero but retained in the selected move details.

Blank dates include all games, including undated games. Date filters exclude
undated games. Passes (played or recommended), missing recommendations and invalid
estimates are omitted and counted. Partial runs contribute available consecutive
positions only. No engine run is started; all visit budgets are included.

The initial dividing lines are distance 3 and loss 3 points; both are adjustable.
These are exploration thresholds, not rank judgements. Near/far is geometric,
not strategic: nearby moves may concern different groups. Distant moves may be good
alternatives. When the played move is among saved candidates, its score gap from
the recommendation is shown separately, using the player's perspective. This is
from the earlier search and may disagree with the before/after loss estimate.

Selected details show the requested visit budget and the actual root visits
before the move. Hover over the counts for visits to the recommendation and
the played move in that search. A missing played candidate has unavailable
visits, even when a separate deeper search exists.

Click dots to select moves. Repeated clicks cycle overlapping dots. Investigate
opens the exact saved run and position on the board. Return to Move map preserves
the collection, selection and thresholds. Refresh reloads saved evidence.

Use this experiment to decide whether spatial comparisons reveal useful study
patterns before adding strategic classifications or grade-dependent thresholds.

## Reading crowded plots

Loss defaults to a compressed log(1 + loss) scale; Linear remains available.
Axis labels are actual point values and distance remains linear. Both scaling
and hit testing use the same coordinates.

The four counts and percentages exclude exact matches to the recommendation;
the denominator is shown. Exact matches have their own count and purple diamond
markers. Their before/after score changes are estimate revisions, not evidence
of selecting a different move. They remain selectable for investigation.
Threshold equality belongs to Near (distance <= threshold) and Costly (loss >=
threshold). Negative losses are retained in details and counted as small loss.
