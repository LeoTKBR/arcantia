// WidgetBlueprintGeneratedClass UI_BP_FailButton.UI_BP_FailButton_C
// Size: 0x430 (Inherited: 0x3e8)
struct UUI_BP_FailButton_C : UTextButtonWidget {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x3e8(0x08)
	struct UWidgetAnimation* OnTextButtonHovered; // 0x3f0(0x08)
	struct USizeBox* ButtonSizeBox; // 0x3f8(0x08)
	struct FMulticastInlineDelegate OnClickEventDispatcher; // 0x400(0x10)
	struct FMulticastInlineDelegate OnButtonHoverDispatcher; // 0x410(0x10)
	struct FMulticastInlineDelegate OnButtonUnhoverDispatcher; // 0x420(0x10)

	void SetButtonText(struct FString newText); // Function UI_BP_FailButton.UI_BP_FailButton_C.SetButtonText // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	struct TArray<struct FString> GatherMenuReaderStrings(int32_t DepthLevel); // Function UI_BP_FailButton.UI_BP_FailButton_C.GatherMenuReaderStrings // (Event|Public|HasOutParms|HasDefaults|BlueprintCallable|BlueprintEvent|BlueprintPure|Const) // @ game+0x3c2e300
	void BndEvt__TheButton_K2Node_ComponentBoundEvent_96_OnButtonReleasedEvent__DelegateSignature(); // Function UI_BP_FailButton.UI_BP_FailButton_C.BndEvt__TheButton_K2Node_ComponentBoundEvent_96_OnButtonReleasedEvent__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__TheButton_K2Node_ComponentBoundEvent_92_OnButtonPressedEvent__DelegateSignature(); // Function UI_BP_FailButton.UI_BP_FailButton_C.BndEvt__TheButton_K2Node_ComponentBoundEvent_92_OnButtonPressedEvent__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__TheButton_K2Node_ComponentBoundEvent_29_OnButtonClickedEvent__DelegateSignature(); // Function UI_BP_FailButton.UI_BP_FailButton_C.BndEvt__TheButton_K2Node_ComponentBoundEvent_29_OnButtonClickedEvent__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__Button_0_K2Node_ComponentBoundEvent_31_OnButtonHoverEvent__DelegateSignature(); // Function UI_BP_FailButton.UI_BP_FailButton_C.BndEvt__Button_0_K2Node_ComponentBoundEvent_31_OnButtonHoverEvent__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void BndEvt__Button_0_K2Node_ComponentBoundEvent_18_OnButtonHoverEvent__DelegateSignature(); // Function UI_BP_FailButton.UI_BP_FailButton_C.BndEvt__Button_0_K2Node_ComponentBoundEvent_18_OnButtonHoverEvent__DelegateSignature // (BlueprintEvent) // @ game+0x3c2e300
	void PreConstruct(bool IsDesignTime); // Function UI_BP_FailButton.UI_BP_FailButton_C.PreConstruct // (BlueprintCosmetic|Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_UI_BP_FailButton(int32_t EntryPoint); // Function UI_BP_FailButton.UI_BP_FailButton_C.ExecuteUbergraph_UI_BP_FailButton // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
	void OnButtonUnhoverDispatcher__DelegateSignature(struct UUI_BP_FailButton_C* TextButton); // Function UI_BP_FailButton.UI_BP_FailButton_C.OnButtonUnhoverDispatcher__DelegateSignature // (Public|Delegate|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnButtonHoverDispatcher__DelegateSignature(struct UUI_BP_FailButton_C* TextButton); // Function UI_BP_FailButton.UI_BP_FailButton_C.OnButtonHoverDispatcher__DelegateSignature // (Public|Delegate|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnClickEventDispatcher__DelegateSignature(struct UUI_BP_FailButton_C* TextButton); // Function UI_BP_FailButton.UI_BP_FailButton_C.OnClickEventDispatcher__DelegateSignature // (Public|Delegate|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
};

