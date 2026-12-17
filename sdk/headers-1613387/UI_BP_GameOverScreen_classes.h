// WidgetBlueprintGeneratedClass UI_BP_GameOverScreen.UI_BP_GameOverScreen_C
// Size: 0x3f2 (Inherited: 0x378)
struct UUI_BP_GameOverScreen_C : UGameOverScreenBase {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x378(0x08)
	struct UWidgetAnimation* AnimateScreenIn; // 0x380(0x08)
	struct UUI_BP_FailButton_C* ExitToMainMenu; // 0x388(0x08)
	struct UUI_BP_Legend_Horizontal_Screen_C* LoadGameLegend; // 0x390(0x08)
	struct UUI_BP_FailButton_C* LoadSave; // 0x398(0x08)
	struct UBorder* LoadSaveResultPopup; // 0x3a0(0x08)
	struct UPhoenixTextBlock* LoadSaveResultStr; // 0x3a8(0x08)
	struct UUI_BP_ParallaxWidget_C* menuPopup; // 0x3b0(0x08)
	struct UPhoenixTextBlock* MissionTitle; // 0x3b8(0x08)
	struct UWidgetSwitcher* OptionsSwitcher; // 0x3c0(0x08)
	struct UUI_BP_FailButton_C* RestartMission; // 0x3c8(0x08)
	struct UCanvasPanel* SavedGames; // 0x3d0(0x08)
	struct UUI_BP_LoadMenu_C* SavedGamesMenu; // 0x3d8(0x08)
	struct UPhoenixTextBlock* tryAgainTitle; // 0x3e0(0x08)
	struct UUI_BP_LegendPopout_C* deathToolTip; // 0x3e8(0x08)
	bool IsLoadingSaveGame; // 0x3f0(0x01)
	bool IsInLoadMenu; // 0x3f1(0x01)

	struct TArray<struct FString> GatherMenuReaderStrings(int32_t DepthLevel); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.GatherMenuReaderStrings // (Event|Public|HasOutParms|HasDefaults|BlueprintCallable|BlueprintEvent|BlueprintPure|Const) // @ game+0x3c2e300
	bool BlueprintOnUMGInputAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.BlueprintOnUMGInputAction // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void Restart(); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.Restart // (Public|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__SavedGamesMenu_K2Node_ComponentBoundEvent_4_OnLoadSave__DelegateSignature(struct FString Filename, int32_t CharacterID); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.BndEvt__SavedGamesMenu_K2Node_ComponentBoundEvent_4_OnLoadSave__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void ShowLoadSaveResultPopup(struct FString ResultMessage, float Duration); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.ShowLoadSaveResultPopup // (Event|Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__LastSave_K2Node_ComponentBoundEvent_2_OnClickEventDispatcher__DelegateSignature(struct UUI_BP_FailButton_C* TextButton); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.BndEvt__LastSave_K2Node_ComponentBoundEvent_2_OnClickEventDispatcher__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__LoadSave_K2Node_ComponentBoundEvent_1_OnClickEventDispatcher__DelegateSignature(struct UUI_BP_FailButton_C* TextButton); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.BndEvt__LoadSave_K2Node_ComponentBoundEvent_1_OnClickEventDispatcher__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__RestartMission_K2Node_ComponentBoundEvent_0_OnClickEventDispatcher__DelegateSignature(struct UUI_BP_FailButton_C* TextButton); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.BndEvt__RestartMission_K2Node_ComponentBoundEvent_0_OnClickEventDispatcher__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__RestartMission_K2Node_ComponentBoundEvent_3_OnButtonHoverDispatcher__DelegateSignature(struct UUI_BP_FailButton_C* TextButton); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.BndEvt__RestartMission_K2Node_ComponentBoundEvent_3_OnButtonHoverDispatcher__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__LoadSave_K2Node_ComponentBoundEvent_5_OnButtonHoverDispatcher__DelegateSignature(struct UUI_BP_FailButton_C* TextButton); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.BndEvt__LoadSave_K2Node_ComponentBoundEvent_5_OnButtonHoverDispatcher__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__ExitToMainMenu_K2Node_ComponentBoundEvent_6_OnButtonHoverDispatcher__DelegateSignature(struct UUI_BP_FailButton_C* TextButton); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.BndEvt__ExitToMainMenu_K2Node_ComponentBoundEvent_6_OnButtonHoverDispatcher__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void Destruct(); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.Destruct // (BlueprintCosmetic|Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void Construct(); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.Construct // (BlueprintCosmetic|Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnIntroStarted(int32_t IntroType, float IntroDuration); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.OnIntroStarted // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnIntroEnded(int32_t IntroType); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.OnIntroEnded // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void CannotAbandonQuest(); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.CannotAbandonQuest // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void SetRestartButtonText(struct FString ButtonText); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.SetRestartButtonText // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void LoadSaveGameFailed(struct UObject* Caller); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.LoadSaveGameFailed // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_UI_BP_GameOverScreen(int32_t EntryPoint); // Function UI_BP_GameOverScreen.UI_BP_GameOverScreen_C.ExecuteUbergraph_UI_BP_GameOverScreen // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
};

