// BlueprintGeneratedClass BP_LumosSpell.BP_LumosSpell_C
// Size: 0xa71 (Inherited: 0xa58)
struct ABP_LumosSpell_C : ALumosSpellTool {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0xa58(0x08)
	struct USceneComponent* DefaultSceneRoot; // 0xa60(0x08)
	struct UInputComponent* ParentInputComponent; // 0xa68(0x08)
	bool IsRunning; // 0xa70(0x01)

	void InpActEvt_Stupefy_K2Node_CustomAnalogInputActionEvent_0(struct FVariantMapHandle VariantMapHandle); // Function BP_LumosSpell.BP_LumosSpell_C.InpActEvt_Stupefy_K2Node_CustomAnalogInputActionEvent_0 // (BlueprintEvent) // @ game+0x3c2e300
	void OnStart(); // Function BP_LumosSpell.BP_LumosSpell_C.OnStart // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnStop(); // Function BP_LumosSpell.BP_LumosSpell_C.OnStop // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_LumosSpell(int32_t EntryPoint); // Function BP_LumosSpell.BP_LumosSpell_C.ExecuteUbergraph_BP_LumosSpell // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
};

