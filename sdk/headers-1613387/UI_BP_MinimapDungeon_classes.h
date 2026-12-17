// WidgetBlueprintGeneratedClass UI_BP_MinimapDungeon.UI_BP_MinimapDungeon_C
// Size: 0x588 (Inherited: 0x578)
struct UUI_BP_MinimapDungeon_C : UMinimapDungeon {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x578(0x08)
	struct UImage* MinimapBackground; // 0x580(0x08)

	void Construct(); // Function UI_BP_MinimapDungeon.UI_BP_MinimapDungeon_C.Construct // (BlueprintCosmetic|Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void SetMapOpacity(float Opacity); // Function UI_BP_MinimapDungeon.UI_BP_MinimapDungeon_C.SetMapOpacity // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ShowMap(bool Visibile); // Function UI_BP_MinimapDungeon.UI_BP_MinimapDungeon_C.ShowMap // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_UI_BP_MinimapDungeon(int32_t EntryPoint); // Function UI_BP_MinimapDungeon.UI_BP_MinimapDungeon_C.ExecuteUbergraph_UI_BP_MinimapDungeon // (Final|UbergraphFunction) // @ game+0x3c2e300
};

