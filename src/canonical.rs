use crate::{
    AnalysisRequest, AnalysisVertex, Board, Colour, GameRecord, Metadata, Move, SetupStone,
};
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

/// Version of the canonical game representation.
///
/// Increment this only if the canonical byte format changes.
const CANONICAL_FORMAT_VERSION: u8 = 1;

/// Domain separator to ensure these hashes cannot be confused with hashes
/// calculated for some other Bermuda data format.
const CANONICAL_MAGIC: &[u8] = b"MOYODB-CANONICAL-GAME";

/// Computes the canonical SHA-256 identity of a game.
///
/// The hash includes:
///
/// - canonical format version;
/// - board size;
/// - final initial board position after all setup edits;
/// - ordered move sequence.
///
/// It deliberately excludes player names, dates, events, results, comments,
/// filenames, SGF formatting, and all other metadata.
pub fn canonical_hash(record: &GameRecord) -> Result<[u8; 32]> {
    let mut hasher = Sha256::new();

    hasher.update(CANONICAL_MAGIC);
    hasher.update([CANONICAL_FORMAT_VERSION]);
    hasher.update([record.board_size]);

    hash_initial_position(&mut hasher, record)?;
    hash_moves(&mut hasher, record);

    Ok(hasher.finalize().into())
}

/// Returns the canonical game hash as lowercase hexadecimal text.
pub fn canonical_hash_hex(record: &GameRecord) -> Result<String> {
    Ok(hash_hex(&canonical_hash(record)?))
}

pub(crate) fn hash_hex(hash: &[u8; 32]) -> String {
    let mut text = String::with_capacity(hash.len() * 2);

    for byte in hash {
        use std::fmt::Write;
        write!(&mut text, "{byte:02x}").expect("writing to String cannot fail");
    }

    text
}

/// Computes the existing canonical game identity from a saved KataGo request.
/// Analysis points use a bottom-up Y axis; game records use the stored
/// top-down row numbering, so convert through the established mapping here.
pub fn canonical_hash_for_analysis(request: &AnalysisRequest) -> Result<[u8; 32]> {
    let size = u16::from(request.board_size);
    anyhow::ensure!(
        (1..=19).contains(&request.board_size),
        "unsupported board size {}",
        request.board_size
    );
    let setup = request
        .initial_stones
        .iter()
        .map(|stone| {
            anyhow::ensure!(
                stone.point.x < request.board_size && stone.point.y < request.board_size,
                "analysis setup stone lies outside the board"
            );
            let point =
                u16::from(request.board_size - 1 - stone.point.y) * size + u16::from(stone.point.x);
            Ok(SetupStone::Add {
                colour: stone.colour,
                point,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let moves = request
        .moves
        .iter()
        .map(|mv| match mv.vertex {
            AnalysisVertex::Point(point) => {
                anyhow::ensure!(
                    point.x < request.board_size && point.y < request.board_size,
                    "analysis move lies outside the board"
                );
                Ok(Move {
                    colour: mv.colour,
                    point: Some(
                        u16::from(request.board_size - 1 - point.y) * size + u16::from(point.x),
                    ),
                })
            }
            AnalysisVertex::Pass => Ok(Move {
                colour: mv.colour,
                point: None,
            }),
        })
        .collect::<Result<Vec<_>>>()?;
    canonical_hash(&GameRecord {
        board_size: request.board_size,
        metadata: Metadata {
            black_rank: None,
            white_rank: None,
            black_player: None,
            white_player: None,
            date: None,
            event: None,
            result: None,
            komi: None,
            handicap: None,
        },
        setup,
        moves,
    })
}

pub fn canonical_hash_hex_for_analysis(request: &AnalysisRequest) -> Result<String> {
    let hash = canonical_hash_for_analysis(request)?;
    let mut text = String::with_capacity(hash.len() * 2);
    for byte in hash {
        use std::fmt::Write;
        write!(text, "{byte:02x}").expect("writing to String cannot fail");
    }
    Ok(text)
}

fn hash_initial_position(hasher: &mut Sha256, record: &GameRecord) -> Result<()> {
    let mut board = Board::new(record.board_size).context("creating canonical setup board")?;

    for setup in &record.setup {
        match *setup {
            SetupStone::Add { colour, point } => board
                .set_setup(colour, point)
                .with_context(|| format!("applying canonical setup stone at point {point}"))?,

            SetupStone::Remove { point } => board
                .clear_setup(point)
                .with_context(|| format!("removing canonical setup stone at point {point}"))?,
        }
    }

    let point_count = u16::from(record.board_size) * u16::from(record.board_size);

    let mut black_points = Vec::new();
    let mut white_points = Vec::new();

    for point in 0..point_count {
        match board.colour_at(point) {
            Some(Colour::Black) => black_points.push(point),
            Some(Colour::White) => white_points.push(point),
            None => {}
        }
    }

    hash_points(hasher, Colour::Black, &black_points);
    hash_points(hasher, Colour::White, &white_points);

    Ok(())
}

fn hash_points(hasher: &mut Sha256, colour: Colour, points: &[u16]) {
    hasher.update([colour_byte(colour)]);

    let count = u16::try_from(points.len())
        .expect("a supported Go board cannot contain more than u16::MAX points");

    hasher.update(count.to_be_bytes());

    for point in points {
        hasher.update(point.to_be_bytes());
    }
}

fn hash_moves(hasher: &mut Sha256, record: &GameRecord) {
    let move_count =
        u32::try_from(record.moves.len()).expect("game contains more than u32::MAX moves");

    hasher.update(move_count.to_be_bytes());

    for mv in &record.moves {
        hasher.update([colour_byte(mv.colour)]);

        match mv.point {
            Some(point) => {
                hasher.update([1]);
                hasher.update(point.to_be_bytes());
            }
            None => {
                hasher.update([0]);
            }
        }
    }
}

fn colour_byte(colour: Colour) -> u8 {
    match colour {
        Colour::Black => 1,
        Colour::White => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{extract_main_variation, parse_collection};

    fn record(sgf: &str) -> GameRecord {
        let collection = parse_collection(sgf.as_bytes()).expect("parse SGF");
        extract_main_variation(&collection).expect("extract main variation")
    }

    #[test]
    fn metadata_does_not_change_hash() {
        let first = record(
            "(;FF[4]GM[1]SZ[19]PB[Alpha]PW[Beta]DT[1923-01-01]EV[Event One]
               ;B[pd];W[dd];B[qp];W[dp])",
        );

        let second = record(
            "(;FF[4]GM[1]SZ[19]PB[Different Black]PW[Different White]
               DT[2026-07-15]EV[Completely Different Event]RE[W+R]
               ;B[pd];W[dd];B[qp];W[dp])",
        );

        assert_eq!(
            canonical_hash(&first).unwrap(),
            canonical_hash(&second).unwrap()
        );
    }

    #[test]
    fn equivalent_setup_positions_have_same_hash() {
        let first = record(
            "(;FF[4]GM[1]SZ[19]
               AB[aa][bb]
               AW[cc]
               ;B[dd];W[ee])",
        );

        let second = record(
            "(;FF[4]GM[1]SZ[19]
               AB[bb][ff][aa]
               AE[ff]
               AW[cc]
               ;B[dd];W[ee])",
        );

        assert_eq!(
            canonical_hash(&first).unwrap(),
            canonical_hash(&second).unwrap()
        );
    }

    #[test]
    fn analysis_request_uses_the_existing_canonical_game_identity() {
        let record = record("(;FF[4]GM[1]SZ[9]AB[aa]AW[bc]PL[W];W[cc];B[];W[dd])");
        let states = crate::replay_positions(&record).unwrap();
        let position = crate::analysis_position_from_states(&states, states.len() - 1).unwrap();
        let request = AnalysisRequest {
            id: String::new(),
            board_size: position.board_size,
            rules: "japanese".into(),
            komi: 6.5,
            initial_stones: position.initial_stones,
            initial_player: position.initial_player,
            moves: position.moves,
            max_visits: 100,
        };
        assert_eq!(
            canonical_hash(&record).unwrap(),
            canonical_hash_for_analysis(&request).unwrap()
        );
    }

    #[test]
    fn different_move_sequences_have_different_hashes() {
        let first = record(
            "(;FF[4]GM[1]SZ[19]
               ;B[pd];W[dd];B[qp])",
        );

        let second = record(
            "(;FF[4]GM[1]SZ[19]
               ;B[pd];W[dd];B[pp])",
        );

        assert_ne!(
            canonical_hash(&first).unwrap(),
            canonical_hash(&second).unwrap()
        );
    }

    #[test]
    fn pass_is_part_of_game_identity() {
        let with_pass = record(
            "(;FF[4]GM[1]SZ[19]
               ;B[pd];W[];B[qp])",
        );

        let without_pass = record(
            "(;FF[4]GM[1]SZ[19]
               ;B[pd];B[qp])",
        );

        assert_ne!(
            canonical_hash(&with_pass).unwrap(),
            canonical_hash(&without_pass).unwrap()
        );
    }
}
