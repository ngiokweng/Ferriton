//! Configurable SVE vector state and byte-row storage for the SME accumulator.

use num_bigint::BigUint;
use num_traits::ToPrimitive;
use std::collections::BTreeMap;

/// First scalable vector register identity; Z0 through Z31 are consecutive.
pub const Z_REGISTER_BASE: u32 = 1500;
/// First predicate register identity; P0 through P15 are consecutive.
pub const P_REGISTER_BASE: u32 = 1532;
/// Identity of the SVE first-fault predicate register.
pub const FFR_REGISTER_ID: u32 = 1548;
/// Identity of the complete SME accumulator array.
pub const ZA_REGISTER_ID: u32 = 1549;
/// Identity of the streaming mode and accumulator enable register.
pub const SVCR_REGISTER_ID: u32 = 1550;
/// First independently addressable byte row of the SME accumulator.
pub const ZA_ROW_REGISTER_BASE: u32 = 1600;
/// First typed tile view of the SME accumulator, in Capstone register order.
pub const ZA_TILE_REGISTER_BASE: u32 = 1900;

pub(crate) fn mask(bits: u32) -> BigUint {
    (BigUint::from(1u32) << bits) - 1u32
}

pub(crate) fn validate_length(bits: u32) -> Result<(), String> {
    if !(128..=2048).contains(&bits) || !bits.is_multiple_of(128) {
        return Err("AArch64 vector length must be a multiple of 128 bits in 128..=2048.".into());
    }
    Ok(())
}

/// Return the physical vector number of any legacy FP/SIMD register view.
pub(crate) fn vector_index(id: u32) -> Option<u32> {
    match id {
        360..=551 => Some((id - 360) % 32),
        Z_REGISTER_BASE..=1531 => Some(id - Z_REGISTER_BASE),
        _ => None,
    }
}

/// Tile number and element size in bytes, in Capstone's register enumeration.
pub(crate) fn tile(id: u32) -> Option<(u32, u32)> {
    match id.checked_sub(ZA_TILE_REGISTER_BASE)? {
        0 => Some((0, 1)),
        n @ 1..=8 => Some((n - 1, 8)),
        n @ 9..=10 => Some((n - 9, 2)),
        n @ 11..=26 => Some((n - 11, 16)),
        n @ 27..=30 => Some((n - 27, 4)),
        _ => None,
    }
}

#[derive(Clone)]
pub(crate) struct ScalableState {
    pub(crate) vl: u32,
    pub(crate) svl: u32,
    pub(crate) svcr: u64,
    values: BTreeMap<u32, BigUint>,
    rows: BTreeMap<u32, BigUint>,
}

impl Default for ScalableState {
    fn default() -> Self {
        Self {
            vl: 128,
            svl: 128,
            svcr: 0,
            values: BTreeMap::new(),
            rows: BTreeMap::new(),
        }
    }
}

impl ScalableState {
    pub(crate) fn active_length(&self) -> u32 {
        if self.svcr & 1 != 0 {
            self.svl
        } else {
            self.vl
        }
    }

    pub(crate) fn clear(&mut self) {
        self.values.clear();
        self.rows.clear();
        self.svcr = 0;
    }

    pub(crate) fn resize(&mut self) {
        let vl = self.active_length();
        for (&id, value) in &mut self.values {
            *value &= mask(if (Z_REGISTER_BASE..=1531).contains(&id) {
                vl
            } else {
                vl / 8
            });
        }
        let row_mask = mask(self.svl);
        self.rows.retain(|&row, value| {
            *value &= &row_mask;
            row < self.svl / 8
        });
    }

    pub(crate) fn read(&self, id: u32) -> BigUint {
        if id == SVCR_REGISTER_ID {
            return BigUint::from(self.svcr);
        }
        if id == ZA_REGISTER_ID {
            let mut value = BigUint::default();
            for (&row, chunk) in &self.rows {
                value |= chunk << (row * self.svl);
            }
            return value;
        }
        if let Some((tile, element_bytes)) = tile(id) {
            // Tiles interleave physical byte rows; packing them row-major keeps
            // horizontal and vertical views consistent with the same ZA bytes.
            let mut value = BigUint::default();
            for row in 0..self.svl / (8 * element_bytes) {
                value |= self.read(ZA_ROW_REGISTER_BASE + tile + row * element_bytes)
                    << (row * self.svl);
            }
            return value;
        }
        if (ZA_ROW_REGISTER_BASE..ZA_ROW_REGISTER_BASE + 256).contains(&id) {
            return self
                .rows
                .get(&(id - ZA_ROW_REGISTER_BASE))
                .cloned()
                .unwrap_or_default();
        }
        self.values.get(&id).cloned().unwrap_or_default()
    }

    pub(crate) fn write(&mut self, id: u32, value: &BigUint) {
        if id == SVCR_REGISTER_ID {
            self.svcr = value.to_u64().unwrap_or(0) & 3;
            self.resize();
        } else if id == ZA_REGISTER_ID {
            let row_mask = mask(self.svl);
            for row in 0..self.svl / 8 {
                self.rows
                    .insert(row, (value >> (row * self.svl)) & &row_mask);
            }
        } else if let Some((tile, element_bytes)) = tile(id) {
            let row_mask = mask(self.svl);
            for row in 0..self.svl / (8 * element_bytes) {
                self.rows.insert(
                    tile + row * element_bytes,
                    (value >> (row * self.svl)) & &row_mask,
                );
            }
        } else if (ZA_ROW_REGISTER_BASE..ZA_ROW_REGISTER_BASE + 256).contains(&id) {
            self.rows
                .insert(id - ZA_ROW_REGISTER_BASE, value & mask(self.svl));
        } else {
            let bits = if (Z_REGISTER_BASE..=1531).contains(&id) {
                self.active_length()
            } else {
                self.active_length() / 8
            };
            self.values.insert(id, value & mask(bits));
        }
    }
}

/// Names are static so lightweight register descriptors remain copyable.
pub(crate) const NAMES: &[(u32, &str)] = &[
    (1500, "z0"),
    (1501, "z1"),
    (1502, "z2"),
    (1503, "z3"),
    (1504, "z4"),
    (1505, "z5"),
    (1506, "z6"),
    (1507, "z7"),
    (1508, "z8"),
    (1509, "z9"),
    (1510, "z10"),
    (1511, "z11"),
    (1512, "z12"),
    (1513, "z13"),
    (1514, "z14"),
    (1515, "z15"),
    (1516, "z16"),
    (1517, "z17"),
    (1518, "z18"),
    (1519, "z19"),
    (1520, "z20"),
    (1521, "z21"),
    (1522, "z22"),
    (1523, "z23"),
    (1524, "z24"),
    (1525, "z25"),
    (1526, "z26"),
    (1527, "z27"),
    (1528, "z28"),
    (1529, "z29"),
    (1530, "z30"),
    (1531, "z31"),
    (1532, "p0"),
    (1533, "p1"),
    (1534, "p2"),
    (1535, "p3"),
    (1536, "p4"),
    (1537, "p5"),
    (1538, "p6"),
    (1539, "p7"),
    (1540, "p8"),
    (1541, "p9"),
    (1542, "p10"),
    (1543, "p11"),
    (1544, "p12"),
    (1545, "p13"),
    (1546, "p14"),
    (1547, "p15"),
    (1548, "ffr"),
    (1549, "za"),
    (1550, "svcr"),
    (1600, "za_row0"),
    (1601, "za_row1"),
    (1602, "za_row2"),
    (1603, "za_row3"),
    (1604, "za_row4"),
    (1605, "za_row5"),
    (1606, "za_row6"),
    (1607, "za_row7"),
    (1608, "za_row8"),
    (1609, "za_row9"),
    (1610, "za_row10"),
    (1611, "za_row11"),
    (1612, "za_row12"),
    (1613, "za_row13"),
    (1614, "za_row14"),
    (1615, "za_row15"),
    (1616, "za_row16"),
    (1617, "za_row17"),
    (1618, "za_row18"),
    (1619, "za_row19"),
    (1620, "za_row20"),
    (1621, "za_row21"),
    (1622, "za_row22"),
    (1623, "za_row23"),
    (1624, "za_row24"),
    (1625, "za_row25"),
    (1626, "za_row26"),
    (1627, "za_row27"),
    (1628, "za_row28"),
    (1629, "za_row29"),
    (1630, "za_row30"),
    (1631, "za_row31"),
    (1632, "za_row32"),
    (1633, "za_row33"),
    (1634, "za_row34"),
    (1635, "za_row35"),
    (1636, "za_row36"),
    (1637, "za_row37"),
    (1638, "za_row38"),
    (1639, "za_row39"),
    (1640, "za_row40"),
    (1641, "za_row41"),
    (1642, "za_row42"),
    (1643, "za_row43"),
    (1644, "za_row44"),
    (1645, "za_row45"),
    (1646, "za_row46"),
    (1647, "za_row47"),
    (1648, "za_row48"),
    (1649, "za_row49"),
    (1650, "za_row50"),
    (1651, "za_row51"),
    (1652, "za_row52"),
    (1653, "za_row53"),
    (1654, "za_row54"),
    (1655, "za_row55"),
    (1656, "za_row56"),
    (1657, "za_row57"),
    (1658, "za_row58"),
    (1659, "za_row59"),
    (1660, "za_row60"),
    (1661, "za_row61"),
    (1662, "za_row62"),
    (1663, "za_row63"),
    (1664, "za_row64"),
    (1665, "za_row65"),
    (1666, "za_row66"),
    (1667, "za_row67"),
    (1668, "za_row68"),
    (1669, "za_row69"),
    (1670, "za_row70"),
    (1671, "za_row71"),
    (1672, "za_row72"),
    (1673, "za_row73"),
    (1674, "za_row74"),
    (1675, "za_row75"),
    (1676, "za_row76"),
    (1677, "za_row77"),
    (1678, "za_row78"),
    (1679, "za_row79"),
    (1680, "za_row80"),
    (1681, "za_row81"),
    (1682, "za_row82"),
    (1683, "za_row83"),
    (1684, "za_row84"),
    (1685, "za_row85"),
    (1686, "za_row86"),
    (1687, "za_row87"),
    (1688, "za_row88"),
    (1689, "za_row89"),
    (1690, "za_row90"),
    (1691, "za_row91"),
    (1692, "za_row92"),
    (1693, "za_row93"),
    (1694, "za_row94"),
    (1695, "za_row95"),
    (1696, "za_row96"),
    (1697, "za_row97"),
    (1698, "za_row98"),
    (1699, "za_row99"),
    (1700, "za_row100"),
    (1701, "za_row101"),
    (1702, "za_row102"),
    (1703, "za_row103"),
    (1704, "za_row104"),
    (1705, "za_row105"),
    (1706, "za_row106"),
    (1707, "za_row107"),
    (1708, "za_row108"),
    (1709, "za_row109"),
    (1710, "za_row110"),
    (1711, "za_row111"),
    (1712, "za_row112"),
    (1713, "za_row113"),
    (1714, "za_row114"),
    (1715, "za_row115"),
    (1716, "za_row116"),
    (1717, "za_row117"),
    (1718, "za_row118"),
    (1719, "za_row119"),
    (1720, "za_row120"),
    (1721, "za_row121"),
    (1722, "za_row122"),
    (1723, "za_row123"),
    (1724, "za_row124"),
    (1725, "za_row125"),
    (1726, "za_row126"),
    (1727, "za_row127"),
    (1728, "za_row128"),
    (1729, "za_row129"),
    (1730, "za_row130"),
    (1731, "za_row131"),
    (1732, "za_row132"),
    (1733, "za_row133"),
    (1734, "za_row134"),
    (1735, "za_row135"),
    (1736, "za_row136"),
    (1737, "za_row137"),
    (1738, "za_row138"),
    (1739, "za_row139"),
    (1740, "za_row140"),
    (1741, "za_row141"),
    (1742, "za_row142"),
    (1743, "za_row143"),
    (1744, "za_row144"),
    (1745, "za_row145"),
    (1746, "za_row146"),
    (1747, "za_row147"),
    (1748, "za_row148"),
    (1749, "za_row149"),
    (1750, "za_row150"),
    (1751, "za_row151"),
    (1752, "za_row152"),
    (1753, "za_row153"),
    (1754, "za_row154"),
    (1755, "za_row155"),
    (1756, "za_row156"),
    (1757, "za_row157"),
    (1758, "za_row158"),
    (1759, "za_row159"),
    (1760, "za_row160"),
    (1761, "za_row161"),
    (1762, "za_row162"),
    (1763, "za_row163"),
    (1764, "za_row164"),
    (1765, "za_row165"),
    (1766, "za_row166"),
    (1767, "za_row167"),
    (1768, "za_row168"),
    (1769, "za_row169"),
    (1770, "za_row170"),
    (1771, "za_row171"),
    (1772, "za_row172"),
    (1773, "za_row173"),
    (1774, "za_row174"),
    (1775, "za_row175"),
    (1776, "za_row176"),
    (1777, "za_row177"),
    (1778, "za_row178"),
    (1779, "za_row179"),
    (1780, "za_row180"),
    (1781, "za_row181"),
    (1782, "za_row182"),
    (1783, "za_row183"),
    (1784, "za_row184"),
    (1785, "za_row185"),
    (1786, "za_row186"),
    (1787, "za_row187"),
    (1788, "za_row188"),
    (1789, "za_row189"),
    (1790, "za_row190"),
    (1791, "za_row191"),
    (1792, "za_row192"),
    (1793, "za_row193"),
    (1794, "za_row194"),
    (1795, "za_row195"),
    (1796, "za_row196"),
    (1797, "za_row197"),
    (1798, "za_row198"),
    (1799, "za_row199"),
    (1800, "za_row200"),
    (1801, "za_row201"),
    (1802, "za_row202"),
    (1803, "za_row203"),
    (1804, "za_row204"),
    (1805, "za_row205"),
    (1806, "za_row206"),
    (1807, "za_row207"),
    (1808, "za_row208"),
    (1809, "za_row209"),
    (1810, "za_row210"),
    (1811, "za_row211"),
    (1812, "za_row212"),
    (1813, "za_row213"),
    (1814, "za_row214"),
    (1815, "za_row215"),
    (1816, "za_row216"),
    (1817, "za_row217"),
    (1818, "za_row218"),
    (1819, "za_row219"),
    (1820, "za_row220"),
    (1821, "za_row221"),
    (1822, "za_row222"),
    (1823, "za_row223"),
    (1824, "za_row224"),
    (1825, "za_row225"),
    (1826, "za_row226"),
    (1827, "za_row227"),
    (1828, "za_row228"),
    (1829, "za_row229"),
    (1830, "za_row230"),
    (1831, "za_row231"),
    (1832, "za_row232"),
    (1833, "za_row233"),
    (1834, "za_row234"),
    (1835, "za_row235"),
    (1836, "za_row236"),
    (1837, "za_row237"),
    (1838, "za_row238"),
    (1839, "za_row239"),
    (1840, "za_row240"),
    (1841, "za_row241"),
    (1842, "za_row242"),
    (1843, "za_row243"),
    (1844, "za_row244"),
    (1845, "za_row245"),
    (1846, "za_row246"),
    (1847, "za_row247"),
    (1848, "za_row248"),
    (1849, "za_row249"),
    (1850, "za_row250"),
    (1851, "za_row251"),
    (1852, "za_row252"),
    (1853, "za_row253"),
    (1854, "za_row254"),
    (1855, "za_row255"),
    (1900, "za0b"),
    (1901, "za0d"),
    (1902, "za1d"),
    (1903, "za2d"),
    (1904, "za3d"),
    (1905, "za4d"),
    (1906, "za5d"),
    (1907, "za6d"),
    (1908, "za7d"),
    (1909, "za0h"),
    (1910, "za1h"),
    (1911, "za0q"),
    (1912, "za1q"),
    (1913, "za2q"),
    (1914, "za3q"),
    (1915, "za4q"),
    (1916, "za5q"),
    (1917, "za6q"),
    (1918, "za7q"),
    (1919, "za8q"),
    (1920, "za9q"),
    (1921, "za10q"),
    (1922, "za11q"),
    (1923, "za12q"),
    (1924, "za13q"),
    (1925, "za14q"),
    (1926, "za15q"),
    (1927, "za0s"),
    (1928, "za1s"),
    (1929, "za2s"),
    (1930, "za3s"),
];
