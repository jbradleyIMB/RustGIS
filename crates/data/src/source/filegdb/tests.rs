//! The writer's geodatabases, read back through the native reader ([`crate::filegdb`]).

use super::write;
use crate::{Dataset, FieldType, Geometry, GeometryType, Value};
use rustgis_geom::Coord;
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

/// Reads written files back: every class, or the one `layer` names.
fn read(files: &HashMap<String, Vec<u8>>, layer: Option<&str>) -> Vec<Dataset> {
    let open = |f: &str| Ok(files.get(f).cloned());
    crate::filegdb::read("written", &open, layer).unwrap().layers.into_iter().map(|(ds, _)| ds).collect()
}

/// The one class `layer` names.
fn class(files: &HashMap<String, Vec<u8>>, layer: &str) -> Dataset {
    let mut all = read(files, Some(layer));
    assert_eq!(all.len(), 1, "{layer}");
    all.remove(0)
}

fn geometries(ds: &Dataset) -> Vec<Option<Geometry>> {
    ds.features.rows().map(|r| r.geometry().cloned()).collect()
}

/// A row's values after the object ID, which the reader gives as the first field.
fn values(ds: &Dataset, row: usize) -> Vec<Value> {
    assert_eq!(ds.fields[0].name, "OBJECTID");
    ds.features.row(row).unwrap().values().skip(1).cloned().collect()
}

/// The classes in a geodatabase folder on disk.
#[cfg(not(target_arch = "wasm32"))]
fn names_in(dir: &Path) -> Vec<String> {
    crate::filegdb::read_dir(dir, None).unwrap().layers.into_iter().map(|(ds, _)| ds.name).collect()
}

/// The classes in a zipped geodatabase.
fn names_in_zip(zip: &[u8]) -> Vec<String> {
    let files: HashMap<String, Vec<u8>> =
        crate::zip::read(zip).unwrap().into_iter().map(|(name, bytes)| (name.rsplit('/').next().unwrap().to_string(), bytes)).collect();
    read(&files, None).into_iter().map(|ds| ds.name).collect()
}

/// Datasets covering what the writer does: every field type, every kind of geometry (and both
/// windings of polygon rings), mixed geometry, a table, awkward names and nulls.
fn writer_sample() -> Vec<Dataset> {
    use crate::GeometryType as G;
    let mut pts = Dataset::new(
        "Cities & Towns",
        G::Point,
        vec![
            crate::Field::new("name", FieldType::Text),
            crate::Field::new("pop", FieldType::Integer),
            crate::Field::new("big", FieldType::Integer),
            crate::Field::new("ratio", FieldType::Double),
            crate::Field::new("capital", FieldType::Boolean),
            crate::Field::new("1st choice", FieldType::Text),
            crate::Field::new("select", FieldType::Text),
            crate::Field::new("OBJECTID", FieldType::Integer),
            crate::Field::new("Name", FieldType::Text),
        ],
    );
    pts.push(
        Some(Geometry::Point(Coord::new(-77.0365, 38.8977))),
        vec![
            Value::Text("Washington ✓".into()),
            Value::Int(689_545),
            Value::Int(4_503_599_627_370_497),
            Value::Float(0.25),
            Value::Bool(true),
            Value::Text("yes".into()),
            Value::Text("a".into()),
            Value::Int(7),
            Value::Text("dup".into()),
        ],
    );
    pts.push(None, vec![Value::Text("Nowhere".into())]);
    pts.push(
        Some(Geometry::Point(Coord::new(2.3522, 48.8566))),
        vec![Value::Null, Value::Int(-5), Value::Null, Value::Float(f64::NAN), Value::Bool(false)],
    );
    let mut lines = Dataset::new("roads", G::Polyline, vec![crate::Field::new("k", FieldType::Integer)]);
    lines.push(
        Some(Geometry::Line(vec![
            vec![Coord::new(0.0, 0.0), Coord::new(1.0, 1.0)],
            vec![Coord::new(5.0, 5.0), Coord::new(6.0, 7.0), Coord::new(8.0, 7.5)],
        ])),
        vec![Value::Int(1)],
    );
    let mut polys = Dataset::new("parcels", G::Polygon, vec![crate::Field::new("k", FieldType::Integer)]);
    // Outer counter-clockwise and its hole clockwise (GeoJSON's winding), then an island
    // already in Esri's winding, not closed.
    let outer = vec![Coord::new(0.0, 0.0), Coord::new(10.0, 0.0), Coord::new(10.0, 10.0), Coord::new(0.0, 10.0), Coord::new(0.0, 0.0)];
    let hole = vec![Coord::new(2.0, 2.0), Coord::new(2.0, 4.0), Coord::new(4.0, 4.0), Coord::new(4.0, 2.0), Coord::new(2.0, 2.0)];
    let island = vec![Coord::new(20.0, 20.0), Coord::new(20.0, 25.0), Coord::new(25.0, 25.0)];
    polys.push(Some(Geometry::Polygon(vec![vec![outer, hole], vec![island]])), vec![Value::Int(1)]);
    let mut mixed = Dataset::new("mixed", G::None, vec![crate::Field::new("k", FieldType::Integer)]);
    mixed.push(Some(Geometry::MultiPoint(vec![Coord::new(1.0, 1.0), Coord::new(2.0, 2.0)])), vec![Value::Int(1)]);
    mixed.push(Some(Geometry::Line(vec![vec![Coord::new(0.0, 0.0), Coord::new(3.0, 3.0)]])), vec![Value::Int(2)]);
    mixed.push(None, vec![Value::Int(3)]);
    let mut table =
        Dataset::new("lookup", G::None, vec![crate::Field::new("code", FieldType::Integer), crate::Field::new("label", FieldType::Text)]);
    table.push(None, vec![Value::Int(1), Value::Text("one".into())]);
    table.push(None, vec![Value::Int(2), Value::Null]);
    vec![pts, lines, polys, mixed, table]
}

#[test]
fn written_geodatabases_read_back() {
    let sample = writer_sample();
    let refs: Vec<&Dataset> = sample.iter().collect();
    let (files, report) = write::encode(&refs).unwrap();
    let names: Vec<&str> = report.classes.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Cities___Towns", "roads", "parcels", "mixed_points", "mixed_lines", "lookup"]);
    assert_eq!(report.classes.iter().map(|c| c.1).collect::<Vec<_>>(), [3, 1, 1, 2, 1, 2]);
    assert!(report.notes.iter().any(|n| n.contains("1st choice written as F_1st_choice")), "{:?}", report.notes);
    assert!(report.notes.iter().any(|n| n.contains("select written as select_")), "{:?}", report.notes);
    assert!(report.notes.iter().any(|n| n.contains("OBJECTID written as OBJECTID_1")), "{:?}", report.notes);
    assert!(report.notes.iter().any(|n| n.contains("Name written as Name_1")), "{:?}", report.notes);
    let files: HashMap<String, Vec<u8>> = files.into_iter().collect();
    assert_eq!(files["gdb"], [5, 0, 0, 0, 0xde, 0xad, 0xbe, 0xef]);
    let read_names: Vec<String> = read(&files, None).into_iter().map(|ds| ds.name).collect();
    assert_eq!(read_names, names);

    let pts = class(&files, "Cities___Towns");
    assert_eq!(pts.geometry_type, GeometryType::Point);
    let fields: Vec<(&str, FieldType)> = pts.fields.iter().skip(1).map(|f| (f.name.as_str(), f.ty)).collect();
    assert_eq!(
        fields,
        [
            ("name", FieldType::Text),
            ("pop", FieldType::Integer),
            ("big", FieldType::Integer),
            ("ratio", FieldType::Double),
            ("capital", FieldType::Integer),
            ("F_1st_choice", FieldType::Text),
            ("select_", FieldType::Text),
            ("OBJECTID_1", FieldType::Integer),
            ("Name_1", FieldType::Text),
        ]
    );
    let g = geometries(&pts);
    assert_eq!(g.len(), 3);
    let Some(Geometry::Point(c)) = g[0] else { panic!("{:?}", g[0]) };
    assert!((c.x + 77.0365).abs() < 1e-7 && (c.y - 38.8977).abs() < 1e-7, "{c:?}");
    assert_eq!(
        values(&pts, 0),
        [
            Value::Text("Washington ✓".into()),
            Value::Int(689_545),
            Value::Int(4_503_599_627_370_497),
            Value::Float(0.25),
            Value::Int(1),
            Value::Text("yes".into()),
            Value::Text("a".into()),
            Value::Int(7),
            Value::Text("dup".into()),
        ]
    );
    assert!(g[1].is_none());
    assert_eq!(values(&pts, 2)[3], Value::Null, "NaN is written as null");
    assert_eq!(values(&pts, 2)[4], Value::Int(0));

    // The hole stays in its polygon and the island is its own, closed: the reader groups rings
    // by winding, so this holds only if the writer wound them as Esri does.
    let polys = class(&files, "parcels");
    let Some(Geometry::Polygon(p)) = &geometries(&polys)[0] else { panic!() };
    assert_eq!(p.len(), 2, "{p:?}");
    assert_eq!(p[0].len(), 2);
    assert!(p[1][0].len() >= 4 && p[1][0].first() == p[1][0].last(), "{:?}", p[1][0]);

    let lines = class(&files, "roads");
    let Some(Geometry::Line(l)) = &geometries(&lines)[0] else { panic!() };
    assert_eq!(l.len(), 2);
    for (got, want) in l[1].iter().zip([Coord::new(5.0, 5.0), Coord::new(6.0, 7.0), Coord::new(8.0, 7.5)]) {
        assert!((got.x - want.x).abs() < 1e-7 && (got.y - want.y).abs() < 1e-7, "{got:?}");
    }

    let mixed_points = geometries(&class(&files, "mixed_points"));
    assert!(matches!(&mixed_points[0], Some(Geometry::MultiPoint(p)) if p.len() == 2));
    assert!(mixed_points[1].is_none(), "features without geometry go with the first kind");

    let lookup = class(&files, "lookup");
    assert_eq!(lookup.geometry_type, GeometryType::None);
    assert_eq!(values(&lookup, 1), [Value::Int(2), Value::Null]);
}

#[test]
fn dates_are_esri_dates() {
    use crate::date::{Date, DateTime};
    let mut ds = Dataset::new(
        "events",
        GeometryType::Point,
        vec![crate::Field::new("day", FieldType::Date), crate::Field::new("at", FieldType::DateTime)],
    );
    let noon = DateTime::parse("2026-03-05T12:30:00").unwrap();
    ds.push(Some(Geometry::Point(Coord::new(1.0, 2.0))), vec![Value::Date(Date::parse("1999-12-31").unwrap()), Value::DateTime(noon)]);
    ds.push(Some(Geometry::Point(Coord::new(1.0, 2.0))), vec![Value::Null, Value::Null]);
    let (files, _) = write::encode(&[&ds]).unwrap();
    let back = class(&files.into_iter().collect(), "events");
    assert!(back.fields.iter().skip(1).all(|f| f.ty.is_temporal()), "{:?}", back.fields);
    let row = values(&back, 0);
    let shown = |v: &Value| v.to_string();
    assert!(shown(&row[0]).starts_with("1999-12-31"), "{row:?}");
    assert!(shown(&row[1]).starts_with("2026-03-05T12:30"), "{row:?}");
    assert_eq!(values(&back, 1), [Value::Null, Value::Null]);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn writing_folders_and_zips() {
    let sample = writer_sample();
    let refs: Vec<&Dataset> = sample.iter().collect();
    let dir = std::env::temp_dir().join(format!("rustgis-filegdb-write-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("out.gdb");
    write::write(&refs, &path).unwrap();
    assert_eq!(names_in(&path).len(), 6);
    // An existing geodatabase (or anything else) is never replaced.
    let again = write::write(&refs, &path).unwrap_err().to_string();
    assert!(again.contains("already exists"), "{again}");
    // Through `io::write_path`, by extension.
    let one = dir.join("roads.gdb");
    assert_eq!(crate::io::write_path(&sample[1], &one).unwrap(), 0);
    assert_eq!(names_in(&one), ["roads"]);
    // Nothing left behind beside them.
    let mut left: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, ["out.gdb", "roads.gdb"]);
    // Zipped for downloading, and read back from the zip.
    let (zip, _) = write::zip(&refs, "sample").unwrap();
    assert_eq!(names_in_zip(&zip).len(), 6);
    let (bytes, _) = crate::io::write_bytes(&sample[2], "gdb").unwrap();
    assert_eq!(names_in_zip(&bytes), ["parcels"]);
    assert!(write::encode(&[]).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn coordinates_outside_lonlat_are_null_shapes() {
    let mut ds = Dataset::new("far", GeometryType::Point, vec![]);
    ds.push(Some(Geometry::Point(Coord::new(-500.0, 0.0))), vec![]);
    ds.push(Some(Geometry::Point(Coord::new(f64::NAN, 0.0))), vec![]);
    ds.push(Some(Geometry::Point(Coord::new(1.0, 1.0))), vec![]);
    let (files, report) = write::encode(&[&ds]).unwrap();
    assert_eq!(report.null_shapes, 2);
    let back = class(&files.into_iter().collect(), "far");
    assert_eq!(geometries(&back).iter().filter(|g| g.is_some()).count(), 1);
}

/// Writes the writer's sample to `RUSTGIS_FILEGDB_WRITE` (a new `.gdb` path), for opening in
/// GDAL and ArcGIS by hand.
#[test]
#[ignore = "writes to a path given by hand"]
#[cfg(not(target_arch = "wasm32"))]
fn write_sample() {
    let sample = writer_sample();
    let refs: Vec<&Dataset> = sample.iter().collect();
    let report = write::write(&refs, Path::new(&std::env::var("RUSTGIS_FILEGDB_WRITE").unwrap())).unwrap();
    println!("{report:?}");
}

#[test]
fn repeated_vertices_are_written_once() {
    let mut ds = Dataset::new("p", GeometryType::Polygon, vec![]);
    let ring = vec![
        Coord::new(0.0, 0.0),
        Coord::new(0.0, 1.0),
        Coord::new(0.0, 1.0),
        Coord::new(1.0, 1.0),
        Coord::new(1.0, 0.0),
        Coord::new(0.0, 0.0),
    ];
    // A ring that collapses once its repeats go: left out, the rest of the polygon kept.
    let sliver = vec![Coord::new(5.0, 5.0), Coord::new(5.0, 5.0), Coord::new(5.0, 5.0 + 1e-12), Coord::new(5.0, 5.0)];
    ds.push(Some(Geometry::Polygon(vec![vec![ring], vec![sliver]])), vec![]);
    let mut lines = Dataset::new("l", GeometryType::Polyline, vec![]);
    lines.push(
        Some(Geometry::Line(vec![
            vec![Coord::new(1.0, 1.0), Coord::new(1.0, 1.0)],
            vec![Coord::new(0.0, 0.0), Coord::new(0.0, 0.0), Coord::new(2.0, 2.0)],
        ])),
        vec![],
    );
    let (files, _) = write::encode(&[&ds, &lines]).unwrap();
    let files: HashMap<String, Vec<u8>> = files.into_iter().collect();
    let Some(Geometry::Polygon(p)) = &geometries(&class(&files, "p"))[0] else { panic!() };
    assert_eq!(p.len(), 1);
    assert_eq!(p[0][0].len(), 5);
    let Some(Geometry::Line(l)) = &geometries(&class(&files, "l"))[0] else { panic!() };
    assert_eq!(l, &[vec![Coord::new(0.0, 0.0), Coord::new(2.0, 2.0)]]);
}
