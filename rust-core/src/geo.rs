//! geo: slippy-map tile math, encoded-polyline codec and distance helpers used by the in-chat
//! map/location features (OSM/2GIS/Google static maps).
//!
//! All math mirrors the standard Web-Mercator tiling scheme (z/x/y, 256px tiles) so the results
//! plug directly into OSM raster URLs and Google/2GIS static endpoints.

/// A WGS84 coordinate in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatLng {
    pub lat: f64,
    pub lon: f64,
}

impl LatLng {
    pub fn new(lat: f64, lon: f64) -> Self {
        LatLng { lat, lon }
    }
}

/// Tile coordinates for a point at a given zoom level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub x: u32,
    pub y: u32,
    pub z: u8,
}

/// Convert a coordinate to the OSM tile that contains it. Latitude is clamped to the Mercator
/// limits so poles do not produce out-of-range tiles.
pub fn lat_lng_to_tile(p: LatLng, z: u8) -> Tile {
    let n = 2f64.powi(z as i32);
    let lat = p.lat.clamp(-85.05112878, 85.05112878);
    let lat_rad = lat.to_radians();
    let x = (p.lon + 180.0) / 360.0 * n;
    let y = (1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
    let max = n as i64;
    Tile {
        x: (x.floor() as i64).rem_euclid(max) as u32,
        y: (y.floor() as i64).clamp(0, max - 1) as u32,
        z,
    }
}

/// Reverse of [`lat_lng_to_tile`]: the coordinate of the tile's top-left corner.
pub fn tile_to_lat_lng(t: Tile) -> LatLng {
    let n = 2f64.powi(t.z as i32);
    let lon = t.x as f64 / n * 360.0 - 180.0;
    let lat_rad = ((1.0 - 2.0 * (t.y as f64) / n) * std::f64::consts::PI)
        .sinh()
        .atan();
    LatLng::new(lat_rad.to_degrees(), lon)
}

/// Great-circle distance in meters between two coordinates (haversine, mean Earth radius).
pub fn distance_m(a: LatLng, b: LatLng) -> f64 {
    const R: f64 = 6_371_008.8;
    let dlat = (b.lat - a.lat).to_radians();
    let dlon = (b.lon - a.lon).to_radians();
    let h = (dlat / 2.0).sin().powi(2)
        + a.lat.to_radians().cos() * b.lat.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * R * h.sqrt().asin()
}

/// Precision factor for the Google encoded-polyline algorithm (1e5).
pub const POLYLINE_PRECISION: f64 = 1e5;

/// Decode a Google encoded polyline (precision 1e5) into coordinates.
pub fn decode_polyline(encoded: &str) -> Vec<LatLng> {
    let bytes = encoded.as_bytes();
    let mut out = Vec::new();
    let (mut lat, mut lon) = (0i64, 0i64);
    let mut i = 0;
    while i < bytes.len() {
        let mut result = 0i64;
        let mut shift = 0;
        let mut b;
        loop {
            if i >= bytes.len() {
                return out;
            }
            b = bytes[i] as i64 - 63;
            i += 1;
            result |= (b & 0x1f) << shift;
            shift += 5;
            if b < 0x20 {
                break;
            }
        }
        lat += if result & 1 != 0 { !(result >> 1) } else { result >> 1 };

        result = 0;
        shift = 0;
        loop {
            if i >= bytes.len() {
                return out;
            }
            b = bytes[i] as i64 - 63;
            i += 1;
            result |= (b & 0x1f) << shift;
            shift += 5;
            if b < 0x20 {
                break;
            }
        }
        lon += if result & 1 != 0 { !(result >> 1) } else { result >> 1 };

        out.push(LatLng::new(
            lat as f64 / POLYLINE_PRECISION,
            lon as f64 / POLYLINE_PRECISION,
        ));
    }
    out
}

/// Encode coordinates into a Google polyline string (precision 1e5).
pub fn encode_polyline(points: &[LatLng]) -> String {
    let mut out = String::new();
    let (mut plat, mut plon) = (0i64, 0i64);
    for p in points {
        let lat = (p.lat * POLYLINE_PRECISION).round() as i64;
        let lon = (p.lon * POLYLINE_PRECISION).round() as i64;
        encode_value(lat - plat, &mut out);
        encode_value(lon - plon, &mut out);
        plat = lat;
        plon = lon;
    }
    out
}

fn encode_value(v: i64, out: &mut String) {
    let mut v = if v < 0 { !(v << 1) } else { v << 1 };
    while v >= 0x20 {
        out.push(((0x20 | (v & 0x1f)) as u8 + 63) as char);
        v >>= 5;
    }
    out.push((v as u8 + 63) as char);
}

/// OSM raster tile URL for the standard tile server (a/b/c subdomains rotate by x+y).
pub fn osm_tile_url(t: Tile) -> String {
    let sub = ["a", "b", "c"][((t.x + t.y) % 3) as usize];
    format!("https://{sub}.tile.openstreetmap.org/{}/{}/{}.png", t.z, t.x, t.y)
}

/// Static map image URL for OSM-based endpoints, centred on a point.
pub fn static_map_url(center: LatLng, z: u8, w: u32, h: u32) -> String {
    format!(
        "https://staticmap.openstreetmap.de/staticmap.php?center={},{}&zoom={}&size={}x{}",
        center.lat, center.lon, z, w, h
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_known_point() {
        // Null Island at zoom 0 is the single tile (0,0,0).
        let t = lat_lng_to_tile(LatLng::new(0.0, 0.0), 0);
        assert_eq!(t, Tile { x: 0, y: 0, z: 0 });
        // London ~ (−0.1276, 51.5074) at z=12 is a stable known tile.
        let t = lat_lng_to_tile(LatLng::new(51.5074, -0.1276), 12);
        assert_eq!((t.x, t.y, t.z), (2046, 1362, 12));
    }

    #[test]
    fn tile_roundtrip_corner() {
        let t = Tile { x: 2046, y: 1362, z: 12 };
        let p = tile_to_lat_lng(t);
        let back = lat_lng_to_tile(p, 12);
        assert_eq!(back, t);
    }

    #[test]
    fn pole_clamped() {
        let t = lat_lng_to_tile(LatLng::new(90.0, 0.0), 3);
        assert_eq!(t.y, 0);
        let t = lat_lng_to_tile(LatLng::new(-90.0, 0.0), 3);
        assert_eq!(t.y, (1 << 3) - 1);
    }

    #[test]
    fn distance_paris_london() {
        let paris = LatLng::new(48.8566, 2.3522);
        let london = LatLng::new(51.5074, -0.1276);
        let d = distance_m(paris, london);
        assert!((d - 343_500.0).abs() < 3_000.0, "got {d}");
    }

    #[test]
    fn polyline_decode_reference() {
        // Classic Google example: (38.5,-120.2), (40.7,-120.95), (43.252,-126.453).
        let pts = decode_polyline("_p~iF~ps|U_ulLnnqC_mqNvxq`@");
        assert_eq!(pts.len(), 3);
        assert!((pts[0].lat - 38.5).abs() < 1e-6 && (pts[0].lon + 120.2).abs() < 1e-6);
        assert!((pts[2].lat - 43.252).abs() < 1e-6 && (pts[2].lon + 126.453).abs() < 1e-6);
    }

    #[test]
    fn polyline_roundtrip() {
        let pts = vec![
            LatLng::new(38.5, -120.2),
            LatLng::new(40.7, -120.95),
            LatLng::new(43.252, -126.453),
        ];
        let enc = encode_polyline(&pts);
        assert_eq!(enc, "_p~iF~ps|U_ulLnnqC_mqNvxq`@");
        let back = decode_polyline(&enc);
        assert_eq!(back.len(), 3);
        for (a, b) in pts.iter().zip(back.iter()) {
            assert!((a.lat - b.lat).abs() < 1e-6 && (a.lon - b.lon).abs() < 1e-6);
        }
    }

    #[test]
    fn osm_url_shape() {
        let url = osm_tile_url(Tile { x: 2046, y: 1362, z: 12 });
        assert!(url.starts_with("https://") && url.ends_with("/12/2046/1362.png"));
    }
}
