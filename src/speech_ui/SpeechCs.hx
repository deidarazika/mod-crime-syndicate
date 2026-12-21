// Crime Syndicate dedicated Scaleform speech-bubble movie (v1.0.0-beta.6).
//
// D3D12-safe design (matches VIper's proven Scaleform rules):
// - Zero `graphics.clear()` after construction.
// - True 12 px rounded corners via 9-slice pre-drawn shapes (4 fixed 12x12 rounded corner
//   quadrants + 5 stretched 1x1 fill strips), so corners stay crisp & unstretched at any size!
// - Sub-pixel float `x`, `y`, `scale`, and continuous float `alpha` (0..100) updated smoothly
//   every render frame from Rust (`g.every(0)`).

import flash.display.Shape;
import flash.display.Sprite;
import flash.text.Font;
import flash.text.TextField;
import flash.text.TextFormat;
import flash.text.TextFormatAlign;

@:font("DejaVuSans.ttf",
	" -~ -ÿ–—‘’“”•…■▲●★☎☠♠♣♥♦♪⚑⚔⚠✉✓✗")
class CsSpeechFont extends Font {}

@:font("DejaVuSans-Bold.ttf",
	" -~ -ÿ–—‘’“”•…■▲●★☎☠♠♣♥♦♪⚑⚔⚠✉✓✗")
class CsSpeechFontBold extends Font {}

class CsSpeechLine {
	static inline var PAD = 12.0;
	static inline var RAD = 12.0;
	static inline var TAIL = 10.0;
	static inline var BG = 0x0B0E14;
	static inline var BG_ALPHA = 0.80;
	static inline var TEXT = 0xF4F6FA;

	public var root:Sprite;

	// 9-slice rounded card (drawn once in constructor, zero graphics.clear() per frame!)
	var cTL:Shape;
	var cTR:Shape;
	var cBL:Shape;
	var cBR:Shape;
	var eTop:Shape;
	var eBot:Shape;
	var eLeft:Shape;
	var eRight:Shape;
	var mCenter:Shape;
	var tail:Shape;

	var nameField:TextField;
	var textField:TextField;
	var shown = false;
	var kind = "";
	var w = -1.0;
	var h = -1.0;
	var nameH = -1.0;
	var name:String = null;
	var text:String = null;
	var color = -1;

	public function new(regular:String, bold:String) {
		root = new Sprite();
		root.visible = false;

		cTL = makeCorner(0);
		cTR = makeCorner(1);
		cBL = makeCorner(2);
		cBR = makeCorner(3);
		eTop = makeUnitRect();
		eBot = makeUnitRect();
		eLeft = makeUnitRect();
		eRight = makeUnitRect();
		mCenter = makeUnitRect();

		root.addChild(mCenter);
		root.addChild(eTop);
		root.addChild(eBot);
		root.addChild(eLeft);
		root.addChild(eRight);
		root.addChild(cTL);
		root.addChild(cTR);
		root.addChild(cBL);
		root.addChild(cBR);

		// Clean smooth pointer triangle narrowing to (0, 0)
		tail = new Shape();
		tail.graphics.beginFill(BG, BG_ALPHA);
		tail.graphics.moveTo(-9, -TAIL);
		tail.graphics.lineTo(9, -TAIL);
		tail.graphics.lineTo(0, 0);
		tail.graphics.lineTo(-9, -TAIL);
		tail.graphics.endFill();
		root.addChild(tail);

		nameField = field(bold, 17);
		textField = field(regular, 20);
		textField.multiline = true;
	}

	static function makeUnitRect():Shape {
		var s = new Shape();
		s.graphics.beginFill(BG, BG_ALPHA);
		s.graphics.drawRect(0, 0, 1, 1);
		s.graphics.endFill();
		return s;
	}

	/** Draws one 12x12 rounded corner quadrant once (`quad`: 0=TL, 1=TR, 2=BL, 3=BR). */
	static function makeCorner(quad:Int):Shape {
		var s = new Shape();
		var r = RAD;
		s.graphics.beginFill(BG, BG_ALPHA);
		if (quad == 0) {
			s.graphics.moveTo(r, 0);
			s.graphics.curveTo(0, 0, 0, r);
			s.graphics.lineTo(r, r);
			s.graphics.lineTo(r, 0);
		} else if (quad == 1) {
			s.graphics.moveTo(0, 0);
			s.graphics.curveTo(r, 0, r, r);
			s.graphics.lineTo(0, r);
			s.graphics.lineTo(0, 0);
		} else if (quad == 2) {
			s.graphics.moveTo(0, 0);
			s.graphics.curveTo(0, r, r, r);
			s.graphics.lineTo(r, 0);
			s.graphics.lineTo(0, 0);
		} else {
			s.graphics.moveTo(r, 0);
			s.graphics.curveTo(r, r, 0, r);
			s.graphics.lineTo(0, 0);
			s.graphics.lineTo(r, 0);
		}
		s.graphics.endFill();
		return s;
	}

	function field(font:String, size:Int):TextField {
		var t = new TextField();
		t.embedFonts = true;
		t.selectable = false;
		t.wordWrap = false;
		t.defaultTextFormat = new TextFormat(font, size, TEXT, null, null, null, null, null, TextFormatAlign.LEFT);
		root.addChild(t);
		return t;
	}

	static function num(s:String, lo:Float, hi:Float):Float {
		var v = Std.parseFloat(s);
		if (!Math.isFinite(v)) return lo;
		return v < lo ? lo : (v > hi ? hi : v);
	}

	public function show(f:Array<String>):Bool {
		if (f.length < 11) return false;
		var bw = num(f[6], 0, 4000);
		var bh = num(f[7], 0, 4000);
		if (bw <= 0 || bh <= 0) return false;
		place(f[0], bw, bh, num(f[8], 0, 400));
		if (f[9] != name) {
			name = f[9];
			nameField.text = name;
			nameField.visible = name != "";
		}
		var c = Std.parseInt(f[5]);
		if (c != null && c != color) {
			color = c;
			nameField.textColor = c;
		}
		if (f[10] != text) {
			text = f[10];
			textField.text = text;
		}
		root.x = num(f[1], -10000, 10000);
		root.y = num(f[2], -10000, 10000);
		var sc = num(f[3], 25, 400) / 100;
		root.scaleX = sc;
		root.scaleY = sc;
		root.alpha = num(f[4], 0, 100) / 100;
		if (!shown) {
			root.visible = true;
			shown = true;
		}
		return true;
	}

	function place(k:String, bw:Float, bh:Float, nh:Float) {
		if (k == kind && bw == w && bh == h && nh == nameH) return;
		kind = k;
		w = bw;
		h = bh;
		nameH = nh;
		var r = RAD;
		var x0 = -bw / 2;
		var y0 = (k == "b" ? -TAIL : 0.0) - bh;
		var iw = bw - 2 * r;
		if (iw < 1.0) iw = 1.0;
		var ih = bh - 2 * r;
		if (ih < 1.0) ih = 1.0;

		cTL.x = x0;
		cTL.y = y0;
		cTR.x = x0 + bw - r;
		cTR.y = y0;
		cBL.x = x0;
		cBL.y = y0 + bh - r;
		cBR.x = x0 + bw - r;
		cBR.y = y0 + bh - r;

		eTop.x = x0 + r;
		eTop.y = y0;
		eTop.scaleX = iw;
		eTop.scaleY = r;

		eBot.x = x0 + r;
		eBot.y = y0 + bh - r;
		eBot.scaleX = iw;
		eBot.scaleY = r;

		eLeft.x = x0;
		eLeft.y = y0 + r;
		eLeft.scaleX = r;
		eLeft.scaleY = ih;

		eRight.x = x0 + bw - r;
		eRight.y = y0 + r;
		eRight.scaleX = r;
		eRight.scaleY = ih;

		mCenter.x = x0 + r;
		mCenter.y = y0 + r;
		mCenter.scaleX = iw;
		mCenter.scaleY = ih;

		tail.visible = k == "b";
		nameField.x = x0 + PAD;
		nameField.y = y0 + PAD;
		nameField.width = bw - 2 * PAD + 4;
		nameField.height = nh + 4;
		textField.x = x0 + PAD;
		textField.y = y0 + PAD + nh;
		textField.width = bw - 2 * PAD + 4;
		textField.height = bh - 2 * PAD - nh + 6;
	}

	public function hide() {
		if (shown) {
			root.visible = false;
			shown = false;
		}
	}
}

class CsSpeechView extends Sprite {
	static inline var LINES = 10;

	var pool:Array<CsSpeechLine> = [];
	var used = 0;

	public function new() {
		super();
		Font.registerFont(CsSpeechFont);
		Font.registerFont(CsSpeechFontBold);
		var regular = new CsSpeechFont().fontName;
		var bold = new CsSpeechFontBold().fontName;
		for (_ in 0...LINES) {
			var l = new CsSpeechLine(regular, bold);
			pool.push(l);
			addChild(l.root);
		}
	}

	@:keep public function speech_frame(spec:String):Int {
		try {
			return frame(spec);
		} catch (e:flash.errors.Error) {
			var root:Dynamic = flash.Lib.current;
			root.speech_error = "error " + e.errorID;
			return -1;
		}
	}

	function frame(spec:String):Int {
		var rows = spec == null || spec == "" ? [] : spec.split("\n");
		var n = 0;
		var i = 0;
		while (i < rows.length) {
			if (n < LINES && pool[n].show(rows[i].split("\t"))) n++;
			i++;
		}
		var j = n;
		while (j < used) {
			pool[j].hide();
			j++;
		}
		used = n;
		return n;
	}

	@:keep public function speech_hide():Bool {
		speech_frame("");
		return true;
	}
}


// Vice-City pure-vector D-Pad + [N]/[Y] Keycap Choice HUD (Haxe 4.3.7, D3D12-safe).
// Drawn once in constructor — ZERO graphics.clear() per frame!
class CsChoiceHud extends Sprite {
	static inline var BG = 0x0B0E14;
	static inline var CYAN = 0x19C7B8;
	static inline var MAGENTA = 0xFF2E88;
	static inline var WHITE = 0xF4F6FA;
	static inline var MUTED = 0x6F7A8C;

	var padGroup:Sprite;
	var keyGroup:Sprite;
	var padLeftGlow:Shape;
	var padRightGlow:Shape;
	var keyLeftGlow:Shape;
	var keyRightGlow:Shape;

	var leftShadow:TextField;
	var leftText:TextField;
	var rightShadow:TextField;
	var rightText:TextField;
	var cdShadow:TextField;
	var cdText:TextField;

	var shown = false;
	var lastMode = "";
	var lastLeft = "";
	var lastRight = "";
	var lastCd = "";
	var localPicked = 0;

	public function new(regular:String, bold:String) {
		super();
		visible = false;

		padGroup = new Sprite();
		addChild(padGroup);

		// D-pad base cross (subtle translucent dark fill + rim outline)
		var base = new Shape();
		base.graphics.beginFill(BG, 0.86);
		base.graphics.lineStyle(1.8, 0x3A4256, 0.85);
		base.graphics.drawRoundRect(-14, -40, 28, 80, 10, 10);
		base.graphics.drawRoundRect(-40, -14, 80, 28, 10, 10);
		base.graphics.endFill();
		// Inner fill patch to unify cross center seamlessly
		base.graphics.beginFill(BG, 0.92);
		base.graphics.drawRect(-13, -13, 26, 26);
		base.graphics.endFill();
		// Center Vice-City dimple
		base.graphics.beginFill(0x161B28, 0.95);
		base.graphics.drawCircle(0, 0, 5.5);
		base.graphics.endFill();
		// Left arm cyan accent rim
		base.graphics.lineStyle(2.2, CYAN, 0.92);
		base.graphics.moveTo(-36, -13);
		base.graphics.lineTo(-14, -13);
		base.graphics.moveTo(-36, 13);
		base.graphics.lineTo(-14, 13);
		// Right arm magenta accent rim
		base.graphics.lineStyle(2.2, MAGENTA, 0.92);
		base.graphics.moveTo(14, -13);
		base.graphics.lineTo(36, -13);
		base.graphics.moveTo(14, 13);
		base.graphics.lineTo(36, 13);
		// Directional chevrons (up/down muted, left/right crisp white)
		drawChevron(base, 0, -29, 0, MUTED, 0.55);
		drawChevron(base, 0, 29, 2, MUTED, 0.55);
		drawChevron(base, -27, 0, 3, WHITE, 0.98);
		drawChevron(base, 27, 0, 1, WHITE, 0.98);
		padGroup.addChild(base);

		padLeftGlow = makeArmGlow(-40, -14, 28, 28, 8, CYAN);
		padRightGlow = makeArmGlow(12, -14, 28, 28, 8, MAGENTA);
		padGroup.addChild(padLeftGlow);
		padGroup.addChild(padRightGlow);

		// Keyboard rounded keycaps [N] (left) and [Y] (right)
		keyGroup = new Sprite();
		keyGroup.visible = false;
		addChild(keyGroup);

		var caps = new Shape();
		caps.graphics.beginFill(BG, 0.90);
		caps.graphics.lineStyle(2.2, CYAN, 0.95);
		caps.graphics.drawRoundRect(-62, -18, 36, 36, 9, 9);
		caps.graphics.endFill();

		caps.graphics.beginFill(BG, 0.90);
		caps.graphics.lineStyle(2.2, MAGENTA, 0.95);
		caps.graphics.drawRoundRect(26, -18, 36, 36, 9, 9);
		caps.graphics.endFill();
		keyGroup.addChild(caps);

		var nCap = makeField(bold, 18, WHITE, TextFormatAlign.CENTER, -62, -12, 36, 26);
		nCap.text = "N";
		keyGroup.addChild(nCap);

		var yCap = makeField(bold, 18, WHITE, TextFormatAlign.CENTER, 26, -12, 36, 26);
		yCap.text = "Y";
		keyGroup.addChild(yCap);

		keyLeftGlow = makeArmGlow(-64, -20, 40, 40, 10, CYAN);
		keyRightGlow = makeArmGlow(24, -20, 40, 40, 10, MAGENTA);
		keyGroup.addChild(keyLeftGlow);
		keyGroup.addChild(keyRightGlow);

		// Crisp white sans-serif labels with dark offset drop shadows (zero bitmap filters)
		leftShadow = makeField(bold, 20, 0x000000, TextFormatAlign.RIGHT, -430, -13, 354, 32);
		leftShadow.alpha = 0.78;
		leftText = makeField(bold, 20, WHITE, TextFormatAlign.RIGHT, -432, -15, 354, 32);
		addChild(leftShadow);
		addChild(leftText);

		rightShadow = makeField(bold, 20, 0x000000, TextFormatAlign.LEFT, 78, -13, 354, 32);
		rightShadow.alpha = 0.78;
		rightText = makeField(bold, 20, WHITE, TextFormatAlign.LEFT, 76, -15, 354, 32);
		addChild(rightShadow);
		addChild(rightText);

		cdShadow = makeField(regular, 14, 0x000000, TextFormatAlign.CENTER, -40, 45, 80, 22);
		cdShadow.alpha = 0.75;
		cdText = makeField(regular, 14, 0xD0D8E8, TextFormatAlign.CENTER, -41, 44, 80, 22);
		addChild(cdShadow);
		addChild(cdText);
	}

	static function makeArmGlow(x:Float, y:Float, w:Float, h:Float, rad:Float, col:Int):Shape {
		var s = new Shape();
		s.graphics.lineStyle(4.5, col, 0.95);
		s.graphics.beginFill(col, 0.34);
		s.graphics.drawRoundRect(x, y, w, h, rad, rad);
		s.graphics.endFill();
		s.alpha = 0;
		s.visible = false;
		return s;
	}

	static function drawChevron(s:Shape, cx:Float, cy:Float, dir:Int, col:Int, a:Float) {
		s.graphics.lineStyle(0, 0, 0);
		s.graphics.beginFill(col, a);
		if (dir == 0) {
			s.graphics.moveTo(cx, cy - 5);
			s.graphics.lineTo(cx + 5, cy + 4);
			s.graphics.lineTo(cx - 5, cy + 4);
		} else if (dir == 1) {
			s.graphics.moveTo(cx + 5, cy);
			s.graphics.lineTo(cx - 4, cy - 5);
			s.graphics.lineTo(cx - 4, cy + 5);
		} else if (dir == 2) {
			s.graphics.moveTo(cx, cy + 5);
			s.graphics.lineTo(cx + 5, cy - 4);
			s.graphics.lineTo(cx - 5, cy - 4);
		} else {
			s.graphics.moveTo(cx - 5, cy);
			s.graphics.lineTo(cx + 4, cy - 5);
			s.graphics.lineTo(cx + 4, cy + 5);
		}
		s.graphics.endFill();
	}

	static function makeField(font:String, size:Int, col:Int, align:TextFormatAlign, fx:Float, fy:Float, fw:Float, fh:Float):TextField {
		var t = new TextField();
		t.embedFonts = true;
		t.selectable = false;
		t.wordWrap = false;
		t.defaultTextFormat = new TextFormat(font, size, col, null, null, null, null, null, align);
		t.x = fx;
		t.y = fy;
		t.width = fw;
		t.height = fh;
		return t;
	}

	static function num(s:String, lo:Float, hi:Float):Float {
		var v = Std.parseFloat(s);
		if (!Math.isFinite(v)) return lo;
		return v < lo ? lo : (v > hi ? hi : v);
	}

	@:keep public function choice_frame(spec:String):Int {
		if (spec == null || spec == "") {
			visible = false;
			shown = false;
			localPicked = 0;
			return 0;
		}
		var f = spec.split("\t");
		if (f.length < 9) return -1;
		var mode = f[0];
		if (mode != lastMode) {
			lastMode = mode;
			var isPad = mode == "pad";
			padGroup.visible = isPad;
			keyGroup.visible = !isPad;
		}
		x = num(f[1], -10000, 10000);
		y = num(f[2], -10000, 10000);
		var sc = num(f[3], 25, 400) / 100.0;
		var picked = Std.parseInt(f[5]);
		if (picked == null) picked = 0;
		if (localPicked != 0 && picked == 0) picked = localPicked;
		var shine = num(f[6], 0, 100) / 100.0;
		var pop = picked != 0 ? (1.0 + 0.08 * shine) : 1.0;
		scaleX = sc * pop;
		scaleY = sc * pop;
		alpha = num(f[4], 0, 100) / 100.0;

		var showL = picked == 1 && shine > 0.01;
		var showR = picked == 2 && shine > 0.01;
		padLeftGlow.visible = showL;
		padLeftGlow.alpha = showL ? shine : 0;
		keyLeftGlow.visible = showL;
		keyLeftGlow.alpha = showL ? shine : 0;

		padRightGlow.visible = showR;
		padRightGlow.alpha = showR ? shine : 0;
		keyRightGlow.visible = showR;
		keyRightGlow.alpha = showR ? shine : 0;

		leftText.textColor = (picked == 1 && shine > 0.05) ? CYAN : WHITE;
		rightText.textColor = (picked == 2 && shine > 0.05) ? MAGENTA : WHITE;

		var lStr = f[7];
		if (lStr != lastLeft) {
			lastLeft = lStr;
			leftText.text = lStr;
			leftShadow.text = lStr;
		}
		var rStr = f[8];
		if (rStr != lastRight) {
			lastRight = rStr;
			rightText.text = rStr;
			rightShadow.text = rStr;
		}
		var cdStr = f.length > 9 ? f[9] : "";
		if (cdStr != lastCd) {
			lastCd = cdStr;
			cdText.text = cdStr;
			cdShadow.text = cdStr;
		}
		visible = true;
		shown = true;
		return 1;
	}

	@:keep public function choice_pick(side:Int):Bool {
		localPicked = side;
		return true;
	}

	@:keep public function choice_hide():Bool {
		choice_frame("");
		return true;
	}
}

class SpeechCs {
	static function main() {
		var root:Dynamic = flash.Lib.current;
		root.speech_stage = 1;
		var v = new CsSpeechView();
		root.addChild(v);
		var c = new CsChoiceHud(new CsSpeechFont().fontName, new CsSpeechFontBold().fontName);
		root.addChild(c);
		root.speech_frame = v.speech_frame;
		root.speech_hide = v.speech_hide;
		root.choice_frame = c.choice_frame;
		root.choice_pick = c.choice_pick;
		root.choice_hide = c.choice_hide;
		root.speech_stage = 2;
	}
}
