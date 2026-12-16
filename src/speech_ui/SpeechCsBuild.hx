import haxe.macro.Context;
import haxe.macro.Expr;

/** Exposes root fields called from Rust (`speech_frame`, `speech_hide`, `speech_stage`, `speech_error`). */
class SpeechCsBuild {
	public static macro function rootFields():Array<Field> {
		var fields = Context.getBuildFields();
		for (name in ["speech_frame", "speech_hide", "speech_stage", "speech_error"])
			fields.push({name: name, access: [APublic], kind: FVar(macro :Dynamic), pos: Context.currentPos()});
		return fields;
	}
}
