use std::collections::VecDeque;
use std::fs;
use std::io::{self, Write};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Change this between 5 and 7 (or any size >= 2) without touching the algorithm.
const SIZE: usize = 7;

// ANSI Color Codes
const RESET: &str = "\x1b[0m";
const GRAY: &str = "\x1b[90m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const RED: &str = "\x1b[31m";
const CYAN: &str = "\x1b[36m";
const CLEAR_SCREEN: &str = "\x1b[2J\x1b[H";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    Wall,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Position {
    row: usize,
    col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    fn as_char(self) -> char {
        match self {
            Direction::Up => 'U',
            Direction::Down => 'D',
            Direction::Left => 'L',
            Direction::Right => 'R',
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum InputError {
    WrongLength,
    InvalidChar(char),
    DuplicateStart,
    DuplicateEnd,
    MissingStart,
    MissingEnd,
    FileError(String),
    Eof,
}

/// Simple LCG pseudo-random number generator seeded by system time (no external crates).
struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    fn from_time() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(123456789);
        Self {
            state: nanos ^ 0x5DEECE66D,
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.state
    }
}

/// Reads a single line from stdin and trims whitespace.
/// Returns Err(InputError::Eof) on closed input (Ctrl+D / Ctrl+Z).
fn read_line_trimmed() -> Result<String, InputError> {
    let mut input = String::new();
    match io::stdin().read_line(&mut input) {
        Ok(0) => Err(InputError::Eof),
        Ok(_) => Ok(input.trim().to_string()),
        Err(_) => Err(InputError::Eof),
    }
}

/// Parses one row of the maze and records any S (start) or E (end) found in it.
fn parse_maze_row(
    line: &str,
    row_idx: usize,
) -> Result<(Vec<Cell>, Option<Position>, Option<Position>), InputError> {
    if line.chars().count() != SIZE {
        return Err(InputError::WrongLength);
    }

    let mut row = Vec::with_capacity(SIZE);
    let mut row_start = None;
    let mut row_end = None;

    for (col_idx, ch) in line.chars().enumerate() {
        match ch {
            '#' => row.push(Cell::Wall),
            '.' => row.push(Cell::Open),
            'S' => {
                if row_start.is_some() {
                    return Err(InputError::DuplicateStart);
                }
                row_start = Some(Position {
                    row: row_idx,
                    col: col_idx,
                });
                row.push(Cell::Open);
            }
            'E' => {
                if row_end.is_some() {
                    return Err(InputError::DuplicateEnd);
                }
                row_end = Some(Position {
                    row: row_idx,
                    col: col_idx,
                });
                row.push(Cell::Open);
            }
            other => return Err(InputError::InvalidChar(other)),
        }
    }

    Ok((row, row_start, row_end))
}

/// Parses a full maze from a slice of string lines.
fn parse_maze_lines(lines: &[&str]) -> Result<(Vec<Vec<Cell>>, Position, Position), InputError> {
    if lines.len() != SIZE {
        return Err(InputError::WrongLength);
    }

    let mut maze = Vec::with_capacity(SIZE);
    let mut start: Option<Position> = None;
    let mut end: Option<Position> = None;

    for (r, line) in lines.iter().enumerate() {
        let (parsed_row, row_start, row_end) = parse_maze_row(line.trim(), r)?;

        if let Some(s) = row_start {
            if start.is_some() {
                return Err(InputError::DuplicateStart);
            }
            start = Some(s);
        }
        if let Some(e) = row_end {
            if end.is_some() {
                return Err(InputError::DuplicateEnd);
            }
            end = Some(e);
        }

        maze.push(parsed_row);
    }

    match (start, end) {
        (Some(s), Some(e)) => Ok((maze, s, e)),
        (None, _) => Err(InputError::MissingStart),
        (_, None) => Err(InputError::MissingEnd),
    }
}

/// Reads the maze interactively from console input with validation loops.
fn read_maze_from_user() -> Result<(Vec<Vec<Cell>>, Position, Position), InputError> {
    loop {
        let mut maze: Vec<Vec<Cell>> = Vec::with_capacity(SIZE);
        let mut start: Option<Position> = None;
        let mut end: Option<Position> = None;

        for r in 0..SIZE {
            loop {
                print!(
                    "Enter row {} ({} chars, # = wall, . = open, S = start, E = end): ",
                    r + 1,
                    SIZE
                );
                let _ = io::stdout().flush();

                let line = read_line_trimmed()?;
                match parse_maze_row(&line, r) {
                    Ok((parsed_row, row_start, row_end)) => {
                        if let Some(s) = row_start {
                            if start.is_some() {
                                println!("{RED}Error: duplicate 'S' (start) found. Try again.{RESET}");
                                continue;
                            }
                            start = Some(s);
                        }
                        if let Some(e) = row_end {
                            if end.is_some() {
                                println!("{RED}Error: duplicate 'E' (end) found. Try again.{RESET}");
                                continue;
                            }
                            end = Some(e);
                        }
                        maze.push(parsed_row);
                        break;
                    }
                    Err(InputError::WrongLength) => {
                        println!(
                            "{RED}Error: a row must have exactly {} characters. Try again.{RESET}",
                            SIZE
                        );
                    }
                    Err(InputError::InvalidChar(c)) => {
                        println!(
                            "{RED}Error: invalid character '{}'. Only #, ., S, and E are allowed. Try again.{RESET}",
                            c
                        );
                    }
                    Err(InputError::DuplicateStart) => {
                        println!("{RED}Error: duplicate 'S' (start) in the same row. Try again.{RESET}");
                    }
                    Err(InputError::DuplicateEnd) => {
                        println!("{RED}Error: duplicate 'E' (end) in the same row. Try again.{RESET}");
                    }
                    Err(e) => return Err(e),
                }
            }
        }

        match (start, end) {
            (Some(s), Some(e)) => {
                println!("{GREEN}Maze loaded successfully!{RESET}");
                return Ok((maze, s, e));
            }
            (None, _) => {
                println!("{RED}Error: maze must contain exactly one 'S'. Please re-enter.{RESET}");
            }
            (_, None) => {
                println!("{RED}Error: maze must contain exactly one 'E'. Please re-enter.{RESET}");
            }
        }
    }
}

/// Generates a random SIZE x SIZE maze where ~25% of non-endpoint cells are walls.
fn generate_random_maze() -> (Vec<Vec<Cell>>, Position, Position) {
    let mut rng = SimpleRng::from_time();
    let start = Position { row: 0, col: 0 };
    let end = Position {
        row: SIZE - 1,
        col: SIZE - 1,
    };

    let mut maze = vec![vec![Cell::Open; SIZE]; SIZE];
    for (r, row) in maze.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            let pos = Position { row: r, col: c };
            if pos != start && pos != end && (rng.next_u64() % 4 == 0) {
                *cell = Cell::Wall;
            }
        }
    }

    (maze, start, end)
}

/// Loads and validates a maze from a text file.
fn load_maze_from_file(path: &str) -> Result<(Vec<Vec<Cell>>, Position, Position), InputError> {
    let content = fs::read_to_string(path)
        .map_err(|e| InputError::FileError(format!("Could not read '{}': {}", path, e)))?;

    let lines: Vec<&str> = content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    parse_maze_lines(&lines)
}

/// Finds the shortest path from `start` to `end` using BFS.
/// Neighbor order: Up, Down, Left, Right.
fn bfs(maze: &[Vec<Cell>], start: Position, end: Position) -> Option<Vec<Position>> {
    if start == end {
        return Some(vec![start]);
    }

    let mut visited = vec![vec![false; SIZE]; SIZE];
    let mut parent: Vec<Vec<Option<Position>>> = vec![vec![None; SIZE]; SIZE];
    let mut queue: VecDeque<Position> = VecDeque::new();

    visited[start.row][start.col] = true;
    queue.push_back(start);

    // Up, Down, Left, Right
    let directions: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

    while let Some(current) = queue.pop_front() {
        if current == end {
            let mut path = Vec::new();
            let mut step = Some(end);
            while let Some(pos) = step {
                path.push(pos);
                step = parent[pos.row][pos.col];
            }
            path.reverse();
            return Some(path);
        }

        for (dr, dc) in directions {
            let nr = current.row as i32 + dr;
            let nc = current.col as i32 + dc;

            if nr >= 0 && nr < SIZE as i32 && nc >= 0 && nc < SIZE as i32 {
                let next = Position {
                    row: nr as usize,
                    col: nc as usize,
                };

                if !visited[next.row][next.col] && maze[next.row][next.col] == Cell::Open {
                    visited[next.row][next.col] = true;
                    parent[next.row][next.col] = Some(current);
                    queue.push_back(next);
                }
            }
        }
    }

    None
}

/// Converts a sequence of adjacent positions into Directions.
fn path_to_moves(path: &[Position]) -> Vec<Direction> {
    let mut moves = Vec::new();
    for pair in path.windows(2) {
        let from = pair[0];
        let to = pair[1];
        if to.row + 1 == from.row && to.col == from.col {
            moves.push(Direction::Up);
        } else if to.row == from.row + 1 && to.col == from.col {
            moves.push(Direction::Down);
        } else if to.row == from.row && to.col + 1 == from.col {
            moves.push(Direction::Left);
        } else if to.row == from.row && to.col == from.col + 1 {
            moves.push(Direction::Right);
        }
    }
    moves
}

/// Renders the maze in ASCII with ANSI colors and an optional partial path overlay.
fn print_ascii_maze(
    maze: &[Vec<Cell>],
    start: Position,
    end: Position,
    path_slice: &[Position],
) {
    for (r, row) in maze.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            let pos = Position { row: r, col: c };
            if pos == start {
                print!("{YELLOW}S{RESET} ");
            } else if pos == end {
                print!("{RED}E{RESET} ");
            } else if path_slice.contains(&pos) {
                print!("{GREEN}*{RESET} ");
            } else {
                match cell {
                    Cell::Wall => print!("{GRAY}#{RESET} "),
                    Cell::Open => print!(". "),
                }
            }
        }
        println!();
    }
    println!(
        "\n{YELLOW}S{RESET} = start  {RED}E{RESET} = end  {GRAY}#{RESET} = wall  . = open  {GREEN}*{RESET} = path"
    );
}

/// Animates walking along the found path step-by-step.
fn animate_path(maze: &[Vec<Cell>], start: Position, end: Position, path: &[Position]) {
    for step in 1..=path.len() {
        print!("{CLEAR_SCREEN}");
        println!("{CYAN}=== Animating Shortest Path (step {}/{}) ==={RESET}\n", step - 1, path.len().saturating_sub(1));
        print_ascii_maze(maze, start, end, &path[..step]);
        let _ = io::stdout().flush();
        thread::sleep(Duration::from_millis(250));
    }
}

/// Prints the BFS result including move count, moves string, coordinates, and ASCII view.
fn print_result(maze: &[Vec<Cell>], start: Position, end: Position, path: Option<&[Position]>) {
    match path {
        Some(cells) => {
            animate_path(maze, start, end, cells);
            let moves = path_to_moves(cells);
            let moves_str: String = moves.iter().map(|d| d.as_char()).collect();
            let cells_str: Vec<String> = cells
                .iter()
                .map(|p| format!("({},{})", p.row, p.col))
                .collect();

            println!("\n{GREEN}Shortest path: {} moves{RESET}", moves.len());
            if !moves_str.is_empty() {
                println!("Moves: {GREEN}{}{RESET}", moves_str);
            }
            println!("Cells: {}", cells_str.join(" "));
        }
        None => {
            print_ascii_maze(maze, start, end, &[]);
            println!("\n{RED}No path found from S to E.{RESET}");
        }
    }
}

fn print_menu() {
    println!("\n{CYAN}====== MAZE SOLVER (BFS) [{SIZE}x{SIZE}] ======{RESET}");
    println!("1. Enter a maze");
    println!("2. Generate a random maze");
    println!("3. Load a maze from a file");
    println!("4. Solve and show the path");
    println!("5. Exit");
    print!("Your choice: ");
    let _ = io::stdout().flush();
}

fn main() {
    let mut current_maze: Option<(Vec<Vec<Cell>>, Position, Position)> = None;

    loop {
        print_menu();
        let choice = match read_line_trimmed() {
            Ok(c) => c,
            Err(InputError::Eof) => {
                println!("\nInput closed. Exiting.");
                break;
            }
            Err(_) => continue,
        };

        match choice.as_str() {
            "1" => match read_maze_from_user() {
                Ok(data) => current_maze = Some(data),
                Err(InputError::Eof) => {
                    println!("\nInput closed. Exiting.");
                    break;
                }
                Err(e) => println!("{RED}Error: {:?}{RESET}", e),
            },
            "2" => {
                let data = generate_random_maze();
                println!("\n{GREEN}Random maze generated:{RESET}");
                print_ascii_maze(&data.0, data.1, data.2, &[]);
                current_maze = Some(data);
            }
            "3" => {
                print!("Enter file path: ");
                let _ = io::stdout().flush();
                let path = match read_line_trimmed() {
                    Ok(p) => p,
                    Err(InputError::Eof) => {
                        println!("\nInput closed. Exiting.");
                        break;
                    }
                    Err(_) => continue,
                };
                match load_maze_from_file(&path) {
                    Ok(data) => {
                        println!("\n{GREEN}Maze loaded from '{}':{RESET}", path);
                        print_ascii_maze(&data.0, data.1, data.2, &[]);
                        current_maze = Some(data);
                    }
                    Err(InputError::FileError(msg)) => println!("{RED}Error: {}{RESET}", msg),
                    Err(e) => println!("{RED}Invalid maze file: {:?}{RESET}", e),
                }
            }
            "4" => match &current_maze {
                Some((maze, start, end)) => {
                    let path = bfs(maze, *start, *end);
                    print_result(maze, *start, *end, path.as_deref());
                }
                None => {
                    println!("{RED}No maze loaded yet. Please choose option 1, 2, or 3 first.{RESET}");
                }
            },
            "5" => {
                println!("{CYAN}Goodbye!{RESET}");
                break;
            }
            _ => {
                println!("{RED}Error: invalid choice. Please enter a number from 1 to 5.{RESET}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_open_maze() -> Vec<Vec<Cell>> {
        vec![vec![Cell::Open; SIZE]; SIZE]
    }

    #[test]
    fn test_parse_valid_row_with_start() {
        let mut s = String::from("S");
        s.push_str(&".".repeat(SIZE - 1));
        let (row, start, end) = parse_maze_row(&s, 0).expect("valid row");
        assert_eq!(row.len(), SIZE);
        assert_eq!(start, Some(Position { row: 0, col: 0 }));
        assert_eq!(end, None);
    }

    #[test]
    fn test_parse_wrong_length() {
        let short = ".".repeat(SIZE - 1);
        assert_eq!(parse_maze_row(&short, 0), Err(InputError::WrongLength));
    }

    #[test]
    fn test_parse_invalid_char() {
        let mut bad = String::from("X");
        bad.push_str(&".".repeat(SIZE - 1));
        assert_eq!(parse_maze_row(&bad, 0), Err(InputError::InvalidChar('X')));
    }

    #[test]
    fn test_bfs_start_equals_end() {
        let maze = make_open_maze();
        let pos = Position { row: 0, col: 0 };
        let path = bfs(&maze, pos, pos).expect("path should exist");
        assert_eq!(path, vec![pos]);
        assert!(path_to_moves(&path).is_empty());
    }

    #[test]
    fn test_bfs_no_path() {
        let mut maze = make_open_maze();
        // Block the entire middle row
        for c in 0..SIZE {
            maze[1][c] = Cell::Wall;
        }
        let start = Position { row: 0, col: 0 };
        let end = Position {
            row: SIZE - 1,
            col: SIZE - 1,
        };
        assert_eq!(bfs(&maze, start, end), None);
    }

    #[test]
    fn test_bfs_open_maze_shortest_length() {
        let maze = make_open_maze();
        let start = Position { row: 0, col: 0 };
        let end = Position {
            row: SIZE - 1,
            col: SIZE - 1,
        };
        let path = bfs(&maze, start, end).expect("path should exist");
        // Manhattan distance on an open SIZE x SIZE grid is 2 * (SIZE - 1)
        assert_eq!(path.len() - 1, 2 * (SIZE - 1));
    }

    #[test]
    fn test_path_to_moves_directions() {
        let path = vec![
            Position { row: 0, col: 0 },
            Position { row: 0, col: 1 },
            Position { row: 1, col: 1 },
            Position { row: 1, col: 0 },
            Position { row: 0, col: 0 },
        ];
        let moves = path_to_moves(&path);
        assert_eq!(
            moves,
            vec![
                Direction::Right,
                Direction::Down,
                Direction::Left,
                Direction::Up
            ]
        );
    }
}