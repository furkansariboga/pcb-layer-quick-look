mod common;
use common::*;
use pcb_core::Model;
use pcb_core::layer::{Kind, Side};
use pcb_core::{load_bytes, Lang, LoadOptions};
use std::f64::consts::PI;

#[test]
fn units_and_number_formats() {
    size(&load("%FSLAX24Y24*%%MOIN*%%ADD10C,0.01*%D10*X0Y0D02*X10000Y0D01*M02*"), 25.4 * 1.01, 0.254);
    size(&load("%FSTAX24Y24*%%MOIN*%%ADD10C,0.01*%D10*X0Y0D02*X01Y0D01*M02*"), 25.4 * 1.01, 0.254);
    // Different numbers of digits for X and Y
    size(&load("%FSLAX23Y34*%%MOMM*%%ADD10C,0.1*%D10*X0Y0D02*X1000Y10000D01*M02*"), 1.1, 1.1);
    // Units by G code, and incremental coordinates
    let m = load("%FSLIX33Y33*%G71*%ADD10C,0.1*%D10*X1000Y0D02*X1000Y0D01*X1000Y500D01*M02*");
    size(&m, 2.1, 0.6);
    near(m.center[0], 2.0, 1e-9);
    let m = load("%FSLAX33Y33*%G70*%ADD10C,0.1*%G91*D10*X1000Y0D02*X1000Y0D01*G90*X1000Y0D01*M02*");
    size(&m, 25.4 * 1.1, 2.54);
    assert!(!m.metric);
    // Decimal points, which some programs write
    size(&load("%FSLAX24Y24*%%MOMM*%%ADD10C,0.1*%D10*X0Y0D02*X1.5Y0D01*M02*"), 1.6, 0.1);
    let m = load("%MOMM*%%ADD10C,0.1*%D10*X0Y0D02*X150000Y0D01*M02*");
    assert!(m.note.contains("number format"), "{}", m.note);
    let m = load("%FSLAX24Y24*%%ADD10C,0.1*%D10*X0Y0D02*X10000Y0D01*M02*");
    assert!(m.note.contains("inches"), "{}", m.note);
}

#[test]
fn standard_apertures() {
    let flash = |aperture: &str| load(&format!("%FSLAX36Y36*%%MOMM*%%ADD20{aperture}*%D20*X5000000Y5000000D03*M02*"));
    let m = flash("C,2");
    near(area(&m), PI, 0.01);
    size(&m, 2.0, 2.0);
    let m = flash("C,2X1");
    near(area(&m), PI * 0.75, 0.01);
    assert!(!dark(&m, 5.0, 5.0) && dark(&m, 5.75, 5.0));
    near(area(&flash("C,2X1X0.5")), PI - 0.5, 0.01);
    let m = flash("R,3X2X1");
    near(area(&m), 6.0 - PI / 4.0, 0.02);
    size(&m, 3.0, 2.0);
    near(area(&flash("R,3X2")), 6.0, 0.02);
    let m = flash("O,3X1");
    near(area(&m), 2.0 + PI / 4.0, 0.01);
    assert!(!dark(&m, 3.55, 5.45) && dark(&m, 3.55, 5.0));
    near(area(&flash("O,1X3X0.5")), 2.0 + PI / 4.0 - PI / 16.0, 0.01);
    // A hexagon has its first corner on the X axis.
    let m = flash("P,2X6");
    size(&m, 2.0, 3f64.sqrt());
    near(area(&m), 1.5 * 3f64.sqrt(), 0.01);
    size(&flash("P,2X6X30"), 3f64.sqrt(), 2.0);
    near(area(&flash("P,2X4X0X0.5")), 2.0 - PI / 16.0, 0.01);
}

#[test]
fn lines_and_modal_codes() {
    let m = mm("D10*X0Y0D02*X10000000D01*Y10000000D01*");
    near(area(&m), 20.0 + PI / 4.0 - 0.0 + 0.0, 0.3);
    assert!(dark(&m, 10.0, 5.0) && dark(&m, 5.0, 0.0) && !dark(&m, 5.0, 5.0));
    assert_eq!((m.strokes, m.flashes), (2, 0));
    // The operation code is repeated when it is missing.
    let m = mm("D10*X0Y0D03*X5000000Y0*X9000000Y0*");
    assert_eq!(m.flashes, 3);
    // Everything in one command, with old G54, spaces and line breaks
    let m = load("%FSLAX36Y36*%\r\n%MOMM*%\r\n%ADD10C,1*%\r\nG54D10*\r\nG01X0Y0D02*\r\nX3000\r\n000Y0D1*\r\nM02*");
    size(&m, 4.0, 1.0);
    // A line of no length is a dot.
    near(area(&mm("D10*X0Y0D02*X0Y0D01*")), PI / 4.0, 0.01);
    // Several commands in one pair of percent signs
    size(&load("%FSLAX36Y36*MOMM*ADD10C,1*LPD*%D10*X0Y0D03*M02*"), 1.0, 1.0);
}

#[test]
fn rectangles_draw_lines_too() {
    let m = mm("D11*X0Y0D02*X10000000Y0D01*");
    size(&m, 12.0, 1.0);
    near(area(&m), 12.0, 0.05);
    let m = mm("D11*X0Y0D02*X10000000Y10000000D01*");
    size(&m, 12.0, 11.0);
    near(area(&m), 2.0 + 10.0 * 3.0, 0.1);
}

#[test]
fn arcs() {
    // A quarter, in both modes and directions
    for body in [
        "G75*D10*X5000000Y0D02*G03*X0Y5000000I-5000000J0D01*",
        "G74*D10*X5000000Y0D02*G03*X0Y5000000I5000000J0D01*",
        "G75*D10*X0Y5000000D02*G02*X5000000Y0I0J-5000000D01*",
        "G74*D10*X0Y5000000D02*G02*X5000000Y0I0J5000000D01*",
        "D10*X0Y5000000D02*G02*X5000000Y0I0J5000000D01*",
        "D10*X0Y5000000D02*G02*X5000000Y0I0J-5000000D01*",
    ] {
        let m = mm(body);
        near(area(&m), PI / 2.0 * 5.0 + PI / 4.0, 0.03);
        let d = 5.0 * 0.5f64.sqrt();
        assert!(dark(&m, d, d) && !dark(&m, 2.5, 2.5) && !dark(&m, -d, d), "{body}");
    }
    // The long way around
    let m = mm("G75*D10*X5000000Y0D02*G02*X0Y5000000I-5000000J0D01*");
    near(area(&m), PI * 1.5 * 5.0 + PI / 4.0, 0.06);
    // A full circle, which only multi quadrant mode has
    let m = mm("G75*D10*X5000000Y0D02*G03*X5000000Y0I-5000000J0D01*");
    size(&m, 11.0, 11.0);
    near(area(&m), PI * 10.0, 0.06);
    near(area(&mm("G74*D10*X5000000Y0D02*G03*X5000000Y0I5000000J0D01*")), PI / 4.0, 0.01);
    // Exact: far fewer than a micrometer away from the real circle
    let m = mm("G75*D10*X50000000Y0D02*G03*X50000000Y0I-50000000J0D01*");
    for c in &m.capsules {
        let (x, y) = ((c.a[0] + c.b[0]) / 2.0, (c.a[1] + c.b[1]) / 2.0);
        near(f64::from(x.hypot(y)), 50.0, 5e-4);
    }
}

#[test]
fn regions() {
    let square = "X0Y0D02*G01*X10000000Y0D01*X10000000Y10000000D01*X0Y10000000D01*X0Y0D01*";
    let m = mm(&format!("G36*{square}G37*"));
    near(area(&m), 100.0, 0.2);
    size(&m, 10.0, 10.0);
    assert_eq!(m.regions, 1);
    // A cut-in: a hole that is connected to the outline by two lines on each other
    let m = mm("G36*X0Y0D02*G01*X10000000D01*Y10000000D01*X0D01*Y0D01*X4000000Y4000000D01*Y6000000D01*X6000000D01*Y4000000D01*X4000000D01*X0Y0D01*G37*");
    near(area(&m), 96.0, 0.2);
    assert!(!dark(&m, 5.0, 5.0));
    // Two contours in one region are added, whatever their direction is.
    let m = mm("G36*X0Y0D02*G01*X4000000D01*Y4000000D01*X0D01*Y0D01*X2000000Y0D02*Y4000000D01*X6000000D01*Y0D01*X2000000D01*G37*");
    near(area(&m), 24.0, 0.1);
    assert!(dark(&m, 3.0, 2.0));
    // With arcs, not closed, and with G36 and G37 in the same command as others
    let m = mm("G75*G36*X5000000Y0D02*G03X-5000000Y0I-5000000J0D01*G01*G37*");
    near(area(&m), PI * 12.5, 0.1);
    // No aperture is needed.
    assert_eq!(m.note, "");
}

#[test]
fn polarity_cuts_what_was_there() {
    let m = mm("D11*X0Y0D03*%LPC*%D10*X0Y0D03*%LPD*%");
    near(area(&m), 2.0 - PI / 4.0, 0.01);
    assert!(!dark(&m, 0.0, 0.0) && dark(&m, 0.8, 0.0));
    // What comes later is not cut.
    let m = mm("D11*X0Y0D03*%LPC*%D10*X0Y0D03*%LPD*%%ADD12C,0.2*%D12*X0Y0D03*");
    assert!(dark(&m, 0.0, 0.0) && !dark(&m, 0.3, 0.0) && dark(&m, 0.8, 0.0));
    // Regions in lines in regions
    let m = mm("G36*X-5000000Y-5000000D02*G01*X5000000D01*Y5000000D01*X-5000000D01*Y-5000000D01*G37*%LPC*%D10*X-9000000Y0D02*X9000000Y0D01*%LPD*%G36*X-1000000Y-1000000D02*X1000000D01*Y1000000D01*X-1000000D01*Y-1000000D01*G37*");
    assert!(dark(&m, 0.0, 0.0) && !dark(&m, 2.0, 0.0) && dark(&m, 2.0, 2.0));
    near(area(&m), 100.0 - 10.0 + 2.0, 0.2);
    // Clear lines outside of the board do not change its size.
    size(&m, 10.0, 10.0);
}

#[test]
fn aperture_transformations() {
    let shape = "%AMT*4,1,3,0,0,2,0,0,1,0,0,0*%%ADD12T*%D12*"; // a triangle toward +X and +Y
    let m = mm(&format!("{shape}X0Y0D03*"));
    near(area(&m), 1.0, 0.01);
    assert!(dark(&m, 0.4, 0.4));
    let m = mm(&format!("%LMX*%{shape}X0Y0D03*"));
    assert!(dark(&m, -0.4, 0.4) && !dark(&m, 0.4, 0.4));
    let m = mm(&format!("%LMXY*%{shape}X0Y0D03*"));
    assert!(dark(&m, -0.4, -0.4));
    let m = mm(&format!("%LR90*%{shape}X0Y0D03*"));
    assert!(dark(&m, -0.4, 0.4) && dark(&m, -0.1, 1.7));
    // The mirror comes before the rotation.
    let m = mm(&format!("%LMX*%%LR90*%{shape}X0Y0D03*"));
    assert!(dark(&m, -0.4, -0.4) && dark(&m, -0.1, -1.7));
    let m = mm(&format!("%LS2*%{shape}X0Y0D03*"));
    near(area(&m), 4.0, 0.02);
    let m = mm("%LS0.5*%D10*X0Y0D02*X1000000Y0D01*%LS1*%X5000000Y0D03*");
    assert!(!dark(&m, 0.0, 0.3) && dark(&m, 5.0, 0.4));
    // N ends the mirror.
    let m = mm(&format!("%LMX*%%LMN*%{shape}X0Y0D03*"));
    assert!(dark(&m, 0.4, 0.4));
}

#[test]
fn step_and_repeat() {
    let m = mm("%SRX3Y2I5.0J4.0*%D10*X0Y0D03*%SR*%X20000000Y0D03*");
    near(area(&m), 7.0 * PI / 4.0, 0.03);
    assert!(dark(&m, 10.0, 4.0) && dark(&m, 20.0, 0.0) && !dark(&m, 20.0, 4.0));
    size(&m, 21.0, 5.0);
    // A new one ends the one before, and the end of the file ends the last.
    let m = mm("%SRX2Y1I5.0J0*%D10*X0Y0D03*%SRX1Y2I0J5.0*%X20000000Y0D03*");
    near(area(&m), 4.0 * PI / 4.0, 0.03);
    // Holes in each copy
    let m = mm("%SRX2Y1I5.0J0*%D11*X0Y0D03*%LPC*%D10*X0Y0D03*%LPD*%%SR*%");
    assert!(!dark(&m, 0.0, 0.0) && !dark(&m, 5.0, 0.0) && dark(&m, 5.8, 0.0));
    // A copy cuts holes into the copies before it.
    let m = mm("%SRX2Y1I1.0J0*%%LPC*%D10*X0Y0D03*%LPD*%%ADD12C,0.1*%D12*X0Y0D03*%SR*%");
    assert!(dark(&m, 0.0, 0.0) && dark(&m, 1.0, 0.0));
}

#[test]
fn aperture_blocks() {
    let block = "%ABD20*%D11*X0Y0D03*%LPC*%D10*X0Y0D03*%LPD*%%AB*%";
    let m = mm(&format!("{block}D20*X10000000Y0D03*X20000000Y0D03*"));
    near(area(&m), 2.0 * (2.0 - PI / 4.0), 0.02);
    assert!(!dark(&m, 10.0, 0.0) && dark(&m, 20.8, 0.0) && !dark(&m, 0.8, 0.0));
    // Mirrored, turned and enlarged as a whole
    let m = mm("%ABD20*%D10*X0Y0D03*X3000000Y0D03*%AB*%D20*%LR90*%%LS2*%X0Y0D03*");
    assert!(dark(&m, 0.0, 6.0) && dark(&m, 0.0, 6.9) && !dark(&m, 3.0, 0.0));
    // With clear polarity, everything in the block changes sides.
    let m = mm(&format!("{block}G36*X-5000000Y-5000000D02*G01*X5000000D01*Y5000000D01*X-5000000D01*Y-5000000D01*G37*D20*%LPC*%X0Y0D03*"));
    assert!(dark(&m, 0.0, 0.0) && !dark(&m, 0.8, 0.0) && dark(&m, 2.0, 0.0));
    // A block in a block, and a repeated block
    let m = mm(&format!("%ABD21*%{block}D20*X0Y0D03*X0Y3000000D03*%AB*%%SRX2Y1I10.0J0*%D21*X0Y0D03*%SR*%"));
    near(area(&m), 4.0 * (2.0 - PI / 4.0), 0.04);
    let m = mm("%ABD20*%D10*X0Y0D03*%AB*%D20*X0Y0D02*X1000000Y0D01*D10*X0Y0D03*");
    assert!(m.note.contains("block aperture"), "{}", m.note);
}

fn with_macro(body: &str, parameters: &str) -> pcb_core::Model {
    load(&format!("%FSLAX36Y36*%\n%MOMM*%\n%AMTEST*\n{body}%\n%ADD12TEST{parameters}*%\nD12*\nX0Y0D03*\nM02*"))
}

#[test]
fn macro_primitives() {
    let m = with_macro("1,1,2,1,0,90*", "");
    near(area(&m), PI, 0.01);
    near(m.center[1], 1.0, 1e-6);
    let m = with_macro("20,1,1,0,0,4,0,90*", "");
    size(&m, 1.0, 4.0);
    near(m.center[1], 2.0, 1e-6);
    let m = with_macro("2,1,1,0,0,4,0,0*", "");
    size(&m, 4.0, 1.0);
    let m = with_macro("21,1,4,1,2,0,90*", "");
    size(&m, 1.0, 4.0);
    near(m.center[1], 2.0, 1e-6);
    let m = with_macro("22,1,4,1,1,2,0*", "");
    near(m.center[0], 3.0, 1e-6);
    near(m.center[1], 2.5, 1e-6);
    let m = with_macro("4,1,4,0,0,2,0,2,2,0,2,0,0,45*", "");
    near(area(&m), 4.0, 0.02);
    size(&m, 8f64.sqrt(), 8f64.sqrt());
    let m = with_macro("5,1,8,0,0,2,22.5*", "");
    near(area(&m), 8.0 * 0.5 * (PI / 4.0).sin(), 0.01);
    near(m.size[0], 2.0 * (PI / 8.0).cos(), 1e-4);
    // Moiré: rings of 1 and a cross
    let m = with_macro("6,0,0,10,1,1,2,0.2,12,0*", "");
    size(&m, 12.0, 12.0);
    assert!(dark(&m, 3.2, 3.2) && !dark(&m, 2.5, 2.5) && dark(&m, 1.8, 1.8) && dark(&m, 5.9, 0.0) && !dark(&m, 1.0, 1.0));
    // Thermal: a ring with four gaps
    let m = with_macro("7,0,0,4,2,0.5,45*", "");
    assert!(dark(&m, 1.5, 0.0) && !dark(&m, 1.06, 1.06) && !dark(&m, 0.0, 0.0));
    near(area(&m), PI * 3.0 - 4.0 * 0.5 * (4.0 - 0.0625f64).sqrt() + 4.0 * 0.5 * (1.0 - 0.0625f64).sqrt(), 0.03);
}

#[test]
fn macro_arithmetic_and_exposure() {
    let m = with_macro("0 a comment, with commas*$3=$1x2+1*21,1,$3,($2-0.5)/2,0,0,0*", ",1.5X2.5");
    size(&m, 4.0, 1.0);
    let m = with_macro("1,1,-$1X-2,0,0*", ",1");
    size(&m, 2.0, 2.0);
    // Variables that were never set are 0.
    let m = with_macro("1,1,2+$9,0,0*", "");
    size(&m, 2.0, 2.0);
    // Exposure off cuts the macro itself, and nothing below it.
    let body = "21,1,4,4,0,0,0*1,0,2,0,0*1,1,1,0,0*";
    let m = with_macro(body, "");
    near(area(&m), 16.0 - PI + PI / 4.0, 0.03);
    let m = load(&format!("%FSLAX36Y36*%%MOMM*%%AMT*{body}%%ADD12T*%%ADD13C,1.6*%D13*X0Y0D03*D12*X0Y0D03*M02*"));
    assert!(dark(&m, 0.7, 0.0) && !dark(&m, 0.9, 0.0) && dark(&m, 1.5, 0.0));
    // The same macro, cleared
    let m = load(&format!("%FSLAX36Y36*%%MOMM*%%AMT*{body}%%ADD12T*%%ADD13R,9X9*%D13*X0Y0D03*%LPC*%D12*X0Y0D03*M02*"));
    assert!(dark(&m, 0.7, 0.0) && !dark(&m, 1.5, 0.0) && !dark(&m, 0.0, 0.0));
    // Inches count for macros too. KiCad's rounded rectangle:
    let m = load(
        "%FSLAX46Y46*%%MOMM*%%AMRoundRect*0 Rectangle with rounded corners*4,1,4,$2,$3,$4,$5,$6,$7,$8,$9,$2,$3,0*\
         1,1,$1+$1,$2,$3*1,1,$1+$1,$4,$5*1,1,$1+$1,$6,$7*1,1,$1+$1,$8,$9*20,1,$1+$1,$2,$3,$4,$5,0*20,1,$1+$1,$4,$5,$6,$7,0*\
         20,1,$1+$1,$6,$7,$8,$9,0*20,1,$1+$1,$8,$9,$2,$3,0*%%ADD10RoundRect,0.25X-0.75X0.25X-0.75X-0.25X0.75X-0.25X0.75X0.25X0*%D10*X0Y0D03*M02*",
    );
    size(&m, 2.0, 1.0);
    near(area(&m), 2.0 - (0.25 - PI / 16.0), 0.01);
    assert_eq!(m.note, "");
    let m = load("%FSLAX36Y36*%%MOMM*%%AMB*1,1,1/0,0,0*1,1,1,0,0*99,1*%%ADD12B*%D12*X0Y0D03*M02*");
    assert!(m.note.contains("“B”"), "{}", m.note);
}

#[test]
fn commands_for_the_whole_image() {
    let image = "D10*X0Y0D03*X10000000Y3000000D03*";
    let m = mm(&format!("%ASAYBX*%{image}"));
    assert!(dark(&m, 3.0, 10.0) && !dark(&m, 10.0, 3.0));
    let m = mm(&format!("%MIA1B0*%{image}"));
    assert!(dark(&m, -10.0, 3.0));
    let m = mm(&format!("%OFA1.5B-2*%{image}"));
    assert!(dark(&m, 11.5, 1.0) && dark(&m, 1.5, -2.0));
    let m = mm(&format!("%SFA2B1*%{image}"));
    assert!(dark(&m, 20.0, 3.0));
    let m = mm(&format!("%IR90*%{image}"));
    assert!(dark(&m, -3.0, 10.0));
    let m = mm(&format!("%IPNEG*%{image}"));
    assert!(!dark(&m, 0.0, 0.0) && !dark(&m, 10.0, 3.0) && dark(&m, 5.0, 1.0));
    near(area(&m), m.size[0] * m.size[1] - PI / 2.0, 0.1);
    assert_eq!(mm(&format!("%IPPOS*%%LNTOP*%%INBOARD*%{image}")).note, "");
}

#[test]
fn layer_kinds() {
    let kind = |text: &str, name: &str| {
        let text = gerber(&format!("{text}D10*X0Y0D03*"));
        let m = load_bytes(text.as_bytes(), name, &LoadOptions::default()).unwrap();
        (m.kind, m.kind_guessed)
    };
    assert_eq!(kind("%TF.FileFunction,Copper,L1,Top*%", "x.gbl"), (Kind::Copper(Side::Top), false));
    assert_eq!(kind("%TF.FileFunction,Copper,L3,Inr,Plane*%", "x"), (Kind::Copper(Side::Inner(3)), false));
    assert_eq!(kind("G04 #@! TF.FileFunction,Soldermask,Bot*", "x"), (Kind::Mask(Side::Bottom), false));
    assert_eq!(kind("%TF.FileFunction,Legend,Top*%", "x"), (Kind::Silk(Side::Top), false));
    assert_eq!(kind("%TF.FileFunction,Profile,NP*%", "x"), (Kind::Outline, false));
    assert_eq!(kind("%TF.FileFunction,Plated,1,4,PTH,Drill*%", "x"), (Kind::PlatedDrill, false));
    assert_eq!(kind("", "Board.GTL"), (Kind::Copper(Side::Top), true));
    assert_eq!(kind("", "board.gm1"), (Kind::Outline, true));
    assert_eq!(kind("", "board.g2"), (Kind::Copper(Side::Inner(2)), true));
    assert_eq!(kind("", "amp-F_Cu.gbr"), (Kind::Copper(Side::Top), true));
    assert_eq!(kind("", "amp-In2_Cu.gbr"), (Kind::Copper(Side::Inner(2)), true));
    assert_eq!(kind("", "amp-Edge_Cuts.gbr"), (Kind::Outline, true));
    assert_eq!(kind("", "silkscreen_bottom.gbr"), (Kind::Silk(Side::Bottom), true));
    assert_eq!(kind("", "something.gbr"), (Kind::Other, false));
    // The size of a board does not include the width of the line around it.
    let m = mm("%TF.FileFunction,Profile,NP*%D10*X0Y0D02*X50000000D01*Y30000000D01*X0D01*Y0D01*");
    size(&m, 50.0, 30.0);
}

#[test]
fn problems_are_named() {
    let note = |body: &str| mm(body).note;
    assert!(note("D77*X0Y0D03*").contains("D77"));
    assert!(note("D10*X0Y0D03*%ZZ1*%").contains("ZZ"));
    assert!(note("X0Y0D02*X1000000Y0D01*").contains("no aperture"));
    assert!(load("%FSLAX36Y36*%%MOMM*%%ADD10C,1*%D10*X0Y0D03*").note.contains("no end mark"));
    assert!(load("G71*D11*X0Y0D02*X1000Y1000D01*M02*").note.contains("RS-274-D"));
    let turkish = LoadOptions { lang: Lang::Turkish, ..LoadOptions::default() };
    let m = load_bytes(gerber("D77*X0Y0D03*").as_bytes(), "x.gtl", &turkish).unwrap();
    assert!(m.note.contains("ince çizildi"), "{}", m.note);
    assert_eq!(m.kind.label(Lang::Turkish), "Üst bakır");
}

#[test]
fn thin_shapes_stay_visible() {
    // 0.02 mm wide, seen at 4 samples per millimeter
    let seen = |m: &Model| {
        let samples = pcb_core::raster::paint(m, 480, 80, pcb_core::raster::Window { scale: 4.0, middle: [0.0; 2] });
        (0..480).filter(|x| (0..80).any(|y| samples[y * 480 + x] > 0)).count()
    };
    let line = mm("%ADD12R,0.02X0.02*%D12*X0Y0D02*X100000000Y3000000D01*");
    assert!(seen(&line) >= 398, "{}", seen(&line));
    let area = mm("G36*X0Y0D02*X100000000Y3000000D01*Y3020000D01*X0Y20000D01*Y0D01*G37*");
    assert!(seen(&area) >= 398, "{}", seen(&area));
    let pad = mm("%ADD12R,100X0.02*%D12*X0Y0D03*");
    assert!(seen(&pad) >= 398, "{}", seen(&pad));
    // Near by, they have their real width.
    for m in [&line, &area, &pad] {
        assert!(!dark(m, m.center[0], m.center[1] + 0.012) && dark(m, m.center[0], m.center[1] + 0.008));
    }
}

#[test]
fn byte_order_mark() {
    assert_eq!(load(&format!("\u{feff}{}", gerber("D10*X0Y0D03*"))).note, "");
}

#[test]
fn comments_with_other_signs() {
    // EAGLE writes X2 attributes like this.
    let text = "G04 EAGLE Gerber X2 export*\nG04 #@! %TF.FileFunction,Copper,L1,Bot,Mixed*\nG75*\n%MOMM*%\n%FSLAX34Y34*%\n%LPD*%\n%ADD10C,1.5*%\nD10*\n\
        X100000Y0D03*\nM02*\n";
    let m = load(text);
    assert_eq!((m.kind, m.note.as_str()), (Kind::Copper(Side::Bottom), ""));
    size(&m, 1.5, 1.5);
    near(m.center[0], 10.0, 1e-9);
    // Numbers and signs
    let m = mm("G04 --Define--*G04 73e50abd 7*G04*G4 -1.5 X9Y9D03*%ICAS*%D10*X0Y0D03*");
    assert_eq!((m.note.as_str(), m.flashes), ("", 1));
    // The * of a comment is missing.
    size(&mm("G04 no end\n%ADD12C,3*%\nD12*X0Y0D03*"), 3.0, 3.0);
}
