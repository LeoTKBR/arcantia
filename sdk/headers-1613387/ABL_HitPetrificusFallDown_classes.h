// AblAbilityBlueprintGeneratedClass ABL_HitPetrificusFallDown.ABL_HitPetrificusFallDown_C
// Size: 0xe8 (Inherited: 0xe0)
struct UABL_HitPetrificusFallDown_C : UAblReactionAbility {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0xe0(0x08)

	bool CustomCanBranchTo(struct UAblAbilityContext* Context); // Function ABL_HitPetrificusFallDown.ABL_HitPetrificusFallDown_C.CustomCanBranchTo // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent|Const) // @ game+0x3c2e300
	void OnAbilityBranch(struct UAblAbilityContext* Context, struct UAblAbility* NextAbility); // Function ABL_HitPetrificusFallDown.ABL_HitPetrificusFallDown_C.OnAbilityBranch // (Event|Public|BlueprintEvent|Const) // @ game+0x3c2e300
	void ExecuteUbergraph_ABL_HitPetrificusFallDown(int32_t EntryPoint); // Function ABL_HitPetrificusFallDown.ABL_HitPetrificusFallDown_C.ExecuteUbergraph_ABL_HitPetrificusFallDown // (Final|UbergraphFunction) // @ game+0x3c2e300
};

