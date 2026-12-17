// WidgetBlueprintGeneratedClass UI_BP_LegendPopout.UI_BP_LegendPopout_C
// Size: 0x278 (Inherited: 0x268)
struct UUI_BP_LegendPopout_C : UUserWidget {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x268(0x08)
	struct UUI_BP_LegendBox_C* LegendBox; // 0x270(0x08)

	void SetLegend(struct TArray<struct FString>& CalloutArray); // Function UI_BP_LegendPopout.UI_BP_LegendPopout_C.SetLegend // (Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void I_SetButtonLegend(struct TArray<struct FString>& LegendArray); // Function UI_BP_LegendPopout.UI_BP_LegendPopout_C.I_SetButtonLegend // (Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_UI_BP_LegendPopout(int32_t EntryPoint); // Function UI_BP_LegendPopout.UI_BP_LegendPopout_C.ExecuteUbergraph_UI_BP_LegendPopout // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
};

