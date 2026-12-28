//! Reading the points of a GPX file.

use std::fmt;

use roxmltree::{Document, Node};

use crate::geo::Point;
use crate::progress::Breadcrumb;

#[derive(Debug)]
pub enum GpxError {
    /// Not well-formed XML.
    Xml(roxmltree::Error),
    /// A point whose latitude or longitude is missing or impossible; the line in the file.
    BadPoint {
        line: u32,
    },
    NoPoints,
}

impl fmt::Display for GpxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(error) => write!(f, "not a valid XML file: {error}"),
            Self::BadPoint { line } => write!(f, "line {line}: bad or missing lat/lon"),
            Self::NoPoints => write!(f, "no track or route points"),
        }
    }
}

impl std::error::Error for GpxError {}

impl From<roxmltree::Error> for GpxError {
    fn from(error: roxmltree::Error) -> Self {
        Self::Xml(error)
    }
}

/// All track points of the file in order, tracks and segments joined into one line. A file without
/// tracks gives its route points.
pub fn parse_gpx(text: &str) -> Result<Vec<Breadcrumb>, GpxError> {
    let document = Document::parse(text)?;
    for tag in ["trkpt", "rtept"] {
        let points = document
            .descendants()
            .filter(|node| node.tag_name().name() == tag)
            .map(|node| read_point(node, &document))
            .collect::<Result<Vec<_>, _>>()?;
        if !points.is_empty() {
            return Ok(points);
        }
    }
    Err(GpxError::NoPoints)
}

fn read_point(node: Node, document: &Document) -> Result<Breadcrumb, GpxError> {
    let degrees = |name, limit: f64| {
        let value: f64 = node.attribute(name)?.trim().parse().ok()?;
        (value.abs() <= limit).then_some(value) // false for NaN as well
    };
    let (Some(lat), Some(lon)) = (degrees("lat", 90.0), degrees("lon", 180.0)) else {
        let line = document.text_pos_at(node.range().start).row;
        return Err(GpxError::BadPoint { line });
    };
    let altitude_m = node
        .children()
        .find(|child| child.tag_name().name() == "ele")
        .and_then(|ele| ele.text()?.trim().parse().ok())
        .filter(|altitude: &f64| altitude.is_finite());
    Ok(Breadcrumb {
        point: Point { lat, lon },
        altitude_m,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_segments_and_reads_altitude() {
        let points = parse_gpx(
            r#"<gpx xmlns="http://www.topografix.com/GPX/1/1"><trk>
                 <trkseg><trkpt lat="42.5" lon="74.5"><ele> 2100.5 </ele></trkpt></trkseg>
                 <trkseg><trkpt lat="42.6" lon="74.6"/><trkpt lat="42.7" lon="74.7"><ele>?</ele></trkpt></trkseg>
               </trk></gpx>"#,
        )
        .unwrap();
        let altitudes: Vec<_> = points.iter().map(|p| p.altitude_m).collect();
        assert_eq!(altitudes, [Some(2100.5), None, None]);
        assert_eq!(
            points[2].point,
            Point {
                lat: 42.7,
                lon: 74.7
            }
        );
    }

    #[test]
    fn falls_back_to_route_points() {
        let points = parse_gpx(r#"<gpx><rte><rtept lat="1" lon="2"/></rte></gpx>"#).unwrap();
        assert_eq!(points.len(), 1);
    }

    #[test]
    fn reports_the_line_of_a_bad_point() {
        for bad in [
            r#"lat="42.5""#,
            r#"lat="NaN" lon="1""#,
            r#"lat="91" lon="1""#,
        ] {
            let text = format!("<gpx>\n<trkpt {bad}/></gpx>");
            let error = parse_gpx(&text).unwrap_err();
            assert_eq!(error.to_string(), "line 2: bad or missing lat/lon", "{bad}");
        }
    }

    #[test]
    fn rejects_other_files() {
        assert!(matches!(parse_gpx("lat,lon"), Err(GpxError::Xml(_))));
        assert!(matches!(parse_gpx("<gpx/>"), Err(GpxError::NoPoints)));
    }
}
