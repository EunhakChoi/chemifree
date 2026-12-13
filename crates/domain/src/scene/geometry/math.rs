//! Hand-written 3-vector and symmetric 3x3 eigen helpers for geometry objects. The domain crate has
//! no numeric dependency, so the few operations needed are written out here.

/// A point, a direction, or one column of a matrix, in three components.
pub(crate) type Vec3 = [f64; 3];

/// The identity matrix, the starting point of the Jacobi iteration.
const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// The upper bound on Jacobi sweeps. Most inputs end here rather than at `SETTLED_OFF_DIAGONAL`,
/// because rounding keeps their off-diagonal entries above it; the sweeps after convergence change
/// the entries only at rounding level.
const MAX_SWEEPS: usize = 64;

/// The off-diagonal energy, the sum of squares, below which the iteration stops. Rounding does not
/// reach it for ordinary input, so this test mainly catches exactly diagonal input.
const SETTLED_OFF_DIAGONAL: f64 = 1e-300;

/// The index pairs rotated in each sweep.
const PAIRS: [(usize, usize); 3] = [(0, 1), (0, 2), (1, 2)];

/// The component-wise sum `a + b`.
pub(crate) fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The component-wise difference `a - b`.
pub(crate) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Every component of `a` multiplied by `k`.
pub(crate) fn scale(a: Vec3, k: f64) -> Vec3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// The dot product of `a` and `b`.
pub(crate) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The cross product `a x b`.
pub(crate) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The Euclidean length of `a`.
pub(crate) fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

/// The vector of length 1 in the direction of `a`, or `None` when `a` has length 0 or a length
/// that is not finite.
pub(crate) fn normalized(a: Vec3) -> Option<Vec3> {
    let length = norm(a);
    if length == 0.0 || !length.is_finite() {
        return None;
    }
    Some(scale(a, 1.0 / length))
}

/// The arithmetic mean of `points`, or `[0.0; 3]` when there are none.
pub(crate) fn mean(points: &[Vec3]) -> Vec3 {
    if points.is_empty() {
        return [0.0; 3];
    }
    let count = points.len() as f64;
    points
        .iter()
        .fold([0.0; 3], |sum, &point| add(sum, point))
        .map(|component| component / count)
}

/// The scatter matrix of `points` about `center`: the sum of `(p - center)(p - center)^T`. It is
/// symmetric, and its eigenvectors are the principal axes of the points.
pub(crate) fn scatter(points: &[Vec3], center: Vec3) -> [[f64; 3]; 3] {
    let mut sum = [[0.0; 3]; 3];
    for &point in points {
        let offset = sub(point, center);
        for (row, &row_component) in sum.iter_mut().zip(&offset) {
            for (cell, &column_component) in row.iter_mut().zip(&offset) {
                *cell += row_component * column_component;
            }
        }
    }
    sum
}

/// The eigenvalues of a symmetric 3x3 matrix in ascending order, each with its unit eigenvector,
/// by cyclic Jacobi rotations. Ties keep the index order. `matrix` must be symmetric, as a
/// scatter matrix is; a non-finite entry gives non-finite results, which callers check before use.
pub(crate) fn symmetric_eigen(matrix: [[f64; 3]; 3]) -> [(f64, Vec3); 3] {
    let mut a = matrix;
    let mut vectors = IDENTITY;
    for _ in 0..MAX_SWEEPS {
        if off_diagonal_energy(&a) < SETTLED_OFF_DIAGONAL {
            break;
        }
        for (p, q) in PAIRS {
            if a[p][q] != 0.0 {
                let rotation = jacobi_rotation(&a, p, q);
                a = mat_mul(transpose(rotation), mat_mul(a, rotation));
                vectors = mat_mul(vectors, rotation);
            }
        }
    }
    let mut pairs = [
        (a[0][0], column(&vectors, 0)),
        (a[1][1], column(&vectors, 1)),
        (a[2][2], column(&vectors, 2)),
    ];
    pairs.sort_by(|left, right| left.0.total_cmp(&right.0));
    pairs.map(|(value, vector)| (value, normalized(vector).unwrap_or(vector)))
}

/// The sum of the squares of the off-diagonal entries.
fn off_diagonal_energy(a: &[[f64; 3]; 3]) -> f64 {
    let mut energy = 0.0;
    for (row, values) in a.iter().enumerate() {
        for (column, value) in values.iter().enumerate() {
            if row != column {
                energy += value * value;
            }
        }
    }
    energy
}

/// The plane rotation that zeroes `a[p][q]`: the identity except in the `(p, q)` block, which
/// holds `c` on the diagonal, `s` at `[p][q]` and `-s` at `[q][p]`.
fn jacobi_rotation(a: &[[f64; 3]; 3], p: usize, q: usize) -> [[f64; 3]; 3] {
    let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
    let sign = if theta < 0.0 { -1.0 } else { 1.0 };
    let t = sign / (theta.abs() + (theta * theta + 1.0).sqrt());
    let c = 1.0 / (t * t + 1.0).sqrt();
    let s = t * c;
    let mut rotation = IDENTITY;
    rotation[p][p] = c;
    rotation[q][q] = c;
    rotation[p][q] = s;
    rotation[q][p] = -s;
    rotation
}

/// The product `a * b` of two 3x3 matrices.
fn mat_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut product = [[0.0; 3]; 3];
    for (row, values) in product.iter_mut().enumerate() {
        for (column, value) in values.iter_mut().enumerate() {
            *value = (0..3).map(|k| a[row][k] * b[k][column]).sum();
        }
    }
    product
}

/// The transpose of a 3x3 matrix.
fn transpose(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for (row, values) in out.iter_mut().enumerate() {
        for (column, value) in values.iter_mut().enumerate() {
            *value = m[column][row];
        }
    }
    out
}

/// Column `index` of a 3x3 matrix, read from top to bottom.
fn column(m: &[[f64; 3]; 3], index: usize) -> Vec3 {
    [m[0][index], m[1][index], m[2][index]]
}
